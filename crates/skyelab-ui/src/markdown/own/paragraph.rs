//! Paragraphs (inline marks, links, `<mark>`, find marks, the fade; inline code and images go to the flow) and code
//! blocks (our highlighter, the actions hook).

use super::blocks::{Draw, Key, Opts, gapped};
use super::flow::{Flow, ImageItem, Item, TextItem};
use super::text::{Run, Text};
use super::wrap::slice;
use crate::{HighlightTheme, syntax::highlight_code};
use gpui::{
    AnyElement, App, ElementId, FontStyle, FontWeight, HighlightStyle, InteractiveElement as _,
    IntoElement, ParentElement as _, SharedString, StrikethroughStyle, Styled as _, UnderlineStyle,
    Window, div, px, relative,
};
use skyelab_core::markdown::{Code, Image, Inline, Link, Mark, Paragraph};
use std::collections::{HashMap, HashSet};
use std::hash::{Hash as _, Hasher as _};
use std::ops::Range;

/// Link ranges and the URLs they open.
type Links = Vec<(Range<usize>, SharedString)>;
use std::sync::Arc;

type Styles = Arc<Vec<(Range<usize>, HighlightStyle)>>;

/// Code blocks colored by our highlighter, by what they hold, so a block is colored once and not every frame; blocks
/// that left the view are dropped after the frame that last drew them.
#[derive(Default)]
pub struct HighlightCache {
    colors: Option<Arc<HighlightTheme>>,
    blocks: HashMap<u64, Styles>,
    used: HashSet<u64>,
}

impl HighlightCache {
    fn get(&mut self, lang: &str, code: &str, colors: &Arc<HighlightTheme>) -> Styles {
        if !self.colors.as_ref().is_some_and(|c| Arc::ptr_eq(c, colors)) {
            self.colors = Some(colors.clone());
            self.blocks.clear();
        }
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (lang, code).hash(&mut h);
        let key = h.finish();
        self.used.insert(key);
        self.blocks
            .entry(key)
            .or_insert_with(|| {
                Arc::new(
                    highlight_code(lang, code, colors)
                        .into_iter()
                        .filter(|(r, _)| r.start <= r.end && r.end <= code.len())
                        .collect(),
                )
            })
            .clone()
    }

    /// Ends a frame: what it didn't draw goes.
    pub fn sweep(&mut self) {
        let used = std::mem::take(&mut self.used);
        self.blocks.retain(|k, _| used.contains(k));
    }
}

/// Merges two lists of runs over one text into ranges that don't overlap, the later layered over the earlier.
fn combine(
    a: impl IntoIterator<Item = (Range<usize>, Run)>,
    b: impl IntoIterator<Item = (Range<usize>, Run)>,
) -> Vec<(Range<usize>, Run)> {
    let (mut ends, mut runs) = (Vec::new(), Vec::new());
    for (range, run) in a.into_iter().chain(b) {
        if !range.is_empty() {
            ends.push((range.start, runs.len(), true));
            ends.push((range.end, runs.len(), false));
            runs.push(run);
        }
    }
    ends.sort_unstable_by_key(|(at, _, _)| *at);
    let (mut out, mut active, mut ix) = (Vec::new(), Vec::<usize>::new(), 0);
    for (at, id, start) in ends {
        if at > ix && !active.is_empty() {
            let run = active
                .iter()
                .fold(Run::default(), |acc, id| layer(acc, &runs[*id]));
            out.push((ix..at, run));
        }
        ix = at;
        if start {
            active.push(id);
        } else {
            active.retain(|a| *a != id);
        }
    }
    out
}

fn layer(mut under: Run, over: &Run) -> Run {
    under.style = under.style.highlight(over.style);
    if over.family.is_some() {
        under.family.clone_from(&over.family);
    }
    under.code |= over.code;
    under
}

/// Fades `runs` by `fades`: the glyphs lose that share of their color, and so do a run's background and decorations,
/// so an underline doesn't show before its text.
fn faded(
    runs: Vec<(Range<usize>, Run)>,
    fades: &[(Range<usize>, f32)],
) -> Vec<(Range<usize>, Run)> {
    if fades.is_empty() {
        return runs;
    }
    let fade_runs = fades.iter().map(|(r, shown)| {
        let style = HighlightStyle {
            fade_out: Some(1. - *shown),
            ..Default::default()
        };
        (
            r.clone(),
            Run {
                style,
                family: None,
                code: false,
            },
        )
    });
    let mut out = combine(runs, fade_runs);
    for (_, run) in &mut out {
        let Some(fade) = run.style.fade_out else {
            continue;
        };
        let style = &mut run.style;
        for color in [
            style.background_color.as_mut(),
            style.underline.as_mut().and_then(|u| u.color.as_mut()),
            style.strikethrough.as_mut().and_then(|s| s.color.as_mut()),
        ]
        .into_iter()
        .flatten()
        {
            color.fade_out(fade);
        }
    }
    out
}

impl Draw<'_> {
    fn mark_run(&self, mark: &Mark) -> Run {
        let mut style = HighlightStyle::default();
        if mark.bold {
            style.font_weight = Some(FontWeight::BOLD);
        }
        if mark.italic {
            style.font_style = Some(FontStyle::Italic);
        }
        if mark.strikethrough {
            style.strikethrough = Some(StrikethroughStyle {
                thickness: px(1.),
                ..Default::default()
            });
        }
        if mark.underline {
            style.underline = Some(UnderlineStyle {
                thickness: px(1.),
                ..Default::default()
            });
        }
        let family = mark.code.then(|| {
            style.background_color = Some(self.style.inline_code_background);
            self.style.mono.clone()
        });
        if let Some(highlight) = &mark.highlight {
            let (background, text) = super::mark_colors(highlight, self.style.background);
            style.background_color = Some(background);
            if let Some(text) = text {
                style.color = Some(text);
            }
        }
        Run {
            style,
            family,
            code: mark.code,
        }
    }

    /// The URL a link opens: its own, or its definition's for a reference link.
    fn link_url(&self, link: &Link) -> SharedString {
        let url = match &link.identifier {
            Some(id) if link.url.is_empty() => {
                self.doc.definition(id).map_or("", |d| d.url.as_str())
            }
            _ => link.url.as_str(),
        };
        url.to_owned().into()
    }

    /// The find marks over the leaf `key` (`len` bytes), in its own offsets.
    fn leaf_marks(&self, key: Option<Key>, len: usize) -> Vec<(Range<usize>, gpui::Hsla)> {
        let Some(start) = key.and_then(|k| self.leaves.get(&k)).copied() else {
            return Vec::new();
        };
        self.marks
            .iter()
            .filter_map(|(r, color)| {
                let (s, e) = (r.start.max(start), r.end.min(start + len));
                (s < e).then(|| (s - start..e - start, *color))
            })
            .collect()
    }

    fn leaf_fades(&self, key: Option<Key>) -> &[(Range<usize>, f32)] {
        key.and_then(|k| self.fades.get(&k))
            .map_or(&[], Vec::as_slice)
    }

    /// The runs and links of `inline`, whose text starts at `at`, added to `runs` and `links`.
    fn inline_runs(
        &self,
        inline: &Inline,
        at: usize,
        runs: &mut Vec<(Range<usize>, Run)>,
        links: &mut Vec<(Range<usize>, SharedString)>,
    ) {
        let mut node = Vec::new();
        for (range, mark) in &inline.marks {
            let range = at + range.start..at + range.end;
            let mut run = self.mark_run(mark);
            if let Some(link) = &mark.link {
                run.style.color = Some(self.style.link);
                run.style.underline = Some(UnderlineStyle {
                    thickness: px(1.),
                    color: Some(self.style.link.opacity(0.4)),
                    ..Default::default()
                });
                links.push((range.clone(), self.link_url(link)));
            }
            node.push((range, run));
        }
        if runs.last().is_some_and(|(last, _): &(Range<usize>, Run)| {
            node.iter()
                .any(|(r, _)| !r.is_empty() && r.start < last.end)
        }) {
            *runs = combine(std::mem::take(runs), node);
        } else {
            runs.extend(combine([], node));
        }
    }

    /// A paragraph's element id: `name` and its block's start (a table cell's is scoped by its cell's own id), or, for
    /// an HTML child, which has no source span, `html` and its place among the spanless leaves drawn so far this
    /// frame, so it stays put while a reply streams after it.
    fn leaf_id(&self, name: &'static str, html: &'static str, key: Option<Key>) -> ElementId {
        match key {
            Some(k) => (name, k.0).into(),
            None => {
                let n = self.spanless.get();
                self.spanless.set(n + 1);
                (html, n).into()
            }
        }
    }

    /// The text of `p` with its runs and links, as one `Text` draws it and a table measures it.
    pub(super) fn text_runs(&self, p: &Paragraph) -> (String, Vec<(Range<usize>, Run)>, Links) {
        let (mut text, mut runs, mut links) = (String::new(), Vec::new(), Vec::new());
        for inline in &p.inlines {
            let at = text.len();
            text.push_str(&inline.text);
            self.inline_runs(inline, at, &mut runs, &mut links);
        }
        (text, runs, links)
    }

    /// A paragraph's text; `key` names its leaf (a heading's is its own block's start). Inline code, an image among
    /// text or several images take the inline flow, one image alone stands as it is, and text alone is one `Text`.
    pub fn paragraph(
        &self,
        p: &Paragraph,
        key: Option<Key>,
        _: &mut Window,
        _: &mut App,
    ) -> AnyElement {
        let images = p.inlines.iter().filter(|i| i.image.is_some()).count();
        let has_text = p.inlines.iter().any(|i| !i.text.is_empty());
        let has_code = p
            .inlines
            .iter()
            .any(|i| i.marks.iter().any(|(_, m)| m.code));
        if has_code || images > 1 || (images > 0 && has_text) {
            return self.flow(p, key);
        }
        if let Some(image) = p.inlines.iter().find_map(|i| i.image.as_ref()) {
            let image = self.image_item(image);
            return div()
                .id(self.leaf_id("own-image-p", "own-image-p-html", key))
                .child(super::image::element(
                    0,
                    &image.source,
                    image.link,
                    (image.size.0, None),
                    self.hooks.on_link.clone(),
                ))
                .into_any_element();
        }
        let (text, runs, links) = self.text_runs(p);
        if text.is_empty() {
            return div().into_any_element();
        }
        let marks = self.leaf_marks(key, text.len());
        Text::new(text.into(), faded(runs, self.leaf_fades(key)))
            .link_id(self.leaf_id("own-links", "own-links-html", key))
            .links(links, self.hooks.on_link.clone())
            .backgrounds(marks)
            .pick(self.pick(super::select::leaf_key(key, p), 0))
            .into_any_element()
    }

    /// Where leaf `key`'s text from `offset` joins the selection, when the view is selectable.
    pub(super) fn pick(&self, key: Key, offset: usize) -> Option<super::select::Pick> {
        Some(super::select::Pick {
            frame: self.frame?.clone(),
            leaf: key,
            offset,
            flow: false,
        })
    }

    fn image_item(&self, image: &Image) -> ImageItem {
        let size = |v: &Option<String>| v.as_deref().and_then(super::image::length);
        ImageItem {
            source: self.images.borrow_mut().source(&image.url),
            link: image.link.as_ref().map(|l| {
                let url = self.link_url(l);
                let name = image
                    .alt
                    .clone()
                    .filter(|a| !a.is_empty())
                    .map_or(url.clone(), Into::into);
                (url, name)
            }),
            size: (size(&image.width), size(&image.height)),
        }
    }

    /// A paragraph as the engine's inline flow: its text cut into items at each image.
    fn flow(&self, p: &Paragraph, key: Option<Key>) -> AnyElement {
        let id = self.leaf_id("own-flow", "own-flow-html", key);
        let flow = Flow::new(
            id,
            self.flow_items(p, key),
            self.hooks.on_link.clone(),
            self.style.chip_radius,
        )
        .pick(self.pick(super::select::leaf_key(key, p), 0));
        div()
            .debug_selector(|| "own-flow".into())
            .child(flow)
            .into_any_element()
    }

    /// The inline flow's items of `p`: its text cut at each image, with the marks and fades of the leaf `key`.
    pub(super) fn flow_items(&self, p: &Paragraph, key: Option<Key>) -> Vec<Item> {
        let marks = self.leaf_marks(key, p.text().len());
        let fades = self.leaf_fades(key);
        let mut items = Vec::new();
        let (mut text, mut runs, mut links, mut consumed) =
            (String::new(), Vec::new(), Vec::new(), 0);
        let mut flush =
            |text: &mut String, runs: &mut Vec<_>, links: &mut Vec<_>, items: &mut Vec<Item>| {
                if text.is_empty() {
                    return;
                }
                let end = consumed + text.len();
                items.push(Item::Text(TextItem {
                    start: consumed,
                    text: std::mem::take(text).into(),
                    runs: faded(std::mem::take(runs), &slice(fades, consumed, end)),
                    links: std::mem::take(links),
                    marks: slice(&marks, consumed, end),
                }));
                consumed = end;
            };
        for inline in &p.inlines {
            let at = text.len();
            text.push_str(&inline.text);
            let Some(image) = &inline.image else {
                self.inline_runs(inline, at, &mut runs, &mut links);
                continue;
            };
            flush(&mut text, &mut runs, &mut links, &mut items);
            items.push(Item::Image(self.image_item(image)));
        }
        flush(&mut text, &mut runs, &mut links, &mut items);
        items
    }

    pub fn code_block(
        &self,
        code: &Code,
        opts: &Opts,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let key = super::blocks::block_key(&code.span);
        let styles = match &code.lang {
            Some(lang) => self
                .highlights
                .borrow_mut()
                .get(lang, &code.code, &self.style.colors),
            None => Arc::default(),
        };
        let runs = styles
            .iter()
            .map(|(r, style)| {
                (
                    r.clone(),
                    Run {
                        style: *style,
                        family: None,
                        code: false,
                    },
                )
            })
            .collect();
        let text = Text::new(code.code.clone().into(), faded(runs, self.leaf_fades(key)))
            .backgrounds(self.leaf_marks(key, code.code.len()))
            .pick(self.pick(super::select::leaf_key(key, code), 0));
        // shortcut: the language label the engine shows when there are no actions; the app always has them.
        let block = div()
            .w_full()
            .min_w_0()
            .px_4()
            .pt(px(14.))
            .pb(px(14.))
            .bg(self.style.code_background)
            .border_1()
            .border_color(self.style.border)
            .font_family(self.style.mono.clone())
            .text_size(self.style.mono_size)
            .line_height(relative(1.6))
            .relative()
            .rounded(self.style.radius)
            .child(text);
        let block = match &self.hooks.code_actions {
            Some(actions) => block
                .id(("codeblock", key.map_or(opts.ix, |k| k.0)))
                .child(
                    div()
                        .id("actions")
                        .absolute()
                        .top_2()
                        .right_2()
                        .bg(self.style.code_background)
                        .rounded(self.style.radius)
                        .child(actions(&super::CodeBlock(code), window, cx)),
                )
                .into_any_element(),
            None => block.into_any_element(),
        };
        gapped(block, self.gap(opts))
    }
}
