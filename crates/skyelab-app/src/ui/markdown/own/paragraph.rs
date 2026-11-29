//! Paragraphs (inline marks, links, find marks, the fade) and code blocks (our highlighter, the actions hook).

use super::blocks::{Draw, Opts, gapped};
use super::text::{Run, Text};
use crate::ui::{HighlightTheme, syntax::highlight_code};
use gpui::{
    AnyElement, App, FontStyle, FontWeight, HighlightStyle, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StrikethroughStyle, Styled as _, UnderlineStyle, Window, div,
    px, relative, rems,
};
use skyelab_core::markdown::{Code, Mark, Paragraph};
use std::collections::{HashMap, HashSet};
use std::hash::{Hash as _, Hasher as _};
use std::ops::Range;
use std::sync::Arc;

type Styles = Arc<Vec<(Range<usize>, HighlightStyle)>>;

/// Code blocks colored by our highlighter, by what they hold, so a block is colored once and not every frame; blocks
/// that left the view are dropped after the frame that last drew them.
#[derive(Default)]
pub(crate) struct HighlightCache {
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
        // shortcut: inline code takes its family and chip color but not its smaller size and insets, which need
        // the inline flow (7d-1b); `<mark>` colors come with it too.
        let family = mark.code.then(|| {
            style = style.highlight(HighlightStyle {
                background_color: Some(self.style.inline_code_background),
                ..Default::default()
            });
            self.style.mono.clone()
        });
        Run { style, family }
    }

    /// The URL a link mark opens: its own, or its definition's for a reference link.
    fn link_url(&self, mark: &Mark) -> Option<SharedString> {
        let link = mark.link.as_ref()?;
        let url = match &link.identifier {
            Some(id) if link.url.is_empty() => {
                self.doc.definition(id).map_or("", |d| d.url.as_str())
            }
            _ => link.url.as_str(),
        };
        Some(url.to_owned().into())
    }

    /// The find marks over the leaf `key` (`len` bytes), in its own offsets.
    fn leaf_marks(&self, key: Option<usize>, len: usize) -> Vec<(Range<usize>, gpui::Hsla)> {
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

    fn leaf_fades(&self, key: Option<usize>) -> &[(Range<usize>, f32)] {
        key.and_then(|k| self.fades.get(&k))
            .map_or(&[], Vec::as_slice)
    }

    /// A paragraph's text; `key` names its leaf (a heading's is its own block's start).
    pub fn paragraph(
        &self,
        p: &Paragraph,
        key: Option<usize>,
        _: &mut Window,
        _: &mut App,
    ) -> AnyElement {
        let (mut text, mut runs, mut links) = (String::new(), Vec::new(), Vec::new());
        for inline in &p.inlines {
            let at = text.len();
            text.push_str(&inline.text);
            let mut node = Vec::new();
            for (range, mark) in &inline.marks {
                let range = at + range.start..at + range.end;
                let mut run = self.mark_run(mark);
                if let Some(url) = self.link_url(mark) {
                    run.style.color = Some(self.style.link);
                    run.style.underline = Some(UnderlineStyle {
                        thickness: px(1.),
                        color: Some(self.style.link.opacity(0.4)),
                        ..Default::default()
                    });
                    links.push((range.clone(), url));
                }
                node.push((range, run));
            }
            if runs.last().is_some_and(|(last, _): &(Range<usize>, Run)| {
                node.iter()
                    .any(|(r, _)| !r.is_empty() && r.start < last.end)
            }) {
                runs = combine(std::mem::take(&mut runs), node);
            } else {
                runs.extend(combine([], node));
            }
        }
        if text.is_empty() {
            return div().into_any_element();
        }
        let marks = self.leaf_marks(key, text.len());
        Text::new(text.into(), faded(runs, self.leaf_fades(key)))
            .links(links, self.hooks.on_link.clone())
            .backgrounds(marks)
            .into_any_element()
    }

    pub fn code_block(
        &self,
        code: &Code,
        opts: &Opts,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let key = code.span.as_ref().map(|s| s.start);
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
                    },
                )
            })
            .collect();
        let text = Text::new(code.code.clone().into(), faded(runs, self.leaf_fades(key)))
            .backgrounds(self.leaf_marks(key, code.code.len()));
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
                .id(("codeblock", key.unwrap_or(opts.ix)))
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
        gapped(
            block,
            if opts.is_last {
                rems(0.)
            } else {
                self.style.paragraph_gap
            },
        )
    }
}
