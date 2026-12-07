//! A Markdown text area's text runs (`md_live` says what each byte looks like): the same runs measure a row for
//! wrapping and draw it, so bold and code text wraps at its own width. A field without `markdown` has no styles and
//! gets the one plain run (or three around a composition) it always had.

use super::Theme;
use super::md_live::{Style, Tone};
use super::text_input::TextInput;
use gpui::{
    Font, FontStyle, FontWeight, Hsla, SharedString, StrikethroughStyle, TextRun, UnderlineStyle,
    px,
};
use std::ops::Range;
use std::rc::Rc;

pub(super) type Styles = Rc<Vec<(Range<usize>, Style)>>;
/// Styles and what they were parsed at: (version, caret, token ranges).
pub(super) type Parsed = ((u64, usize, Vec<Range<usize>>), Styles);

/// The fonts and colors a text area's runs take.
#[derive(Clone)]
pub(super) struct Paint {
    pub font: Font,
    pub mono: SharedString,
    pub color: Hsla,
    muted: Hsla,
    faint: Hsla,
    link: Hsla,
    fill: Hsla,
}

impl Paint {
    pub fn new(font: Font, color: Hsla, theme: &Theme) -> Self {
        Self {
            font,
            mono: theme.mono_font_family.clone(),
            color,
            muted: theme.muted_foreground,
            // A set alpha that reads on both themes (a fraction of a theme color vanishes in one of them).
            faint: theme.muted_foreground.opacity(0.5),
            link: theme.link,
            fill: theme.muted,
        }
    }

    fn run(&self, len: usize, style: Style, underline: bool) -> TextRun {
        let mut font = self.font.clone();
        if style.bold {
            font.weight = FontWeight::BOLD;
        }
        if style.italic {
            font.style = FontStyle::Italic;
        }
        if style.mono {
            font.family = self.mono.clone();
        }
        let color = match style.tone {
            Tone::Text => self.color,
            Tone::Muted => self.muted,
            Tone::Faint => self.faint,
            Tone::Link => self.link,
        };
        TextRun {
            len,
            font,
            color,
            background_color: style.fill.then_some(self.fill),
            underline: underline.then_some(UnderlineStyle {
                thickness: px(1.),
                color: Some(self.color),
                wavy: false,
            }),
            strikethrough: style.strike.then_some(StrikethroughStyle {
                thickness: px(1.),
                color: Some(color),
            }),
        }
    }
}

/// The runs for `range` of the text: cut where a style starts or ends and around `marked` (underlined).
pub(super) fn runs(
    range: Range<usize>,
    styles: &[(Range<usize>, Style)],
    marked: &Range<usize>,
    paint: &Paint,
) -> Vec<TextRun> {
    let inside = |c: usize| c > range.start && c < range.end;
    let mut cuts = vec![range.start, range.end];
    let first = styles.partition_point(|(r, _)| r.end <= range.start);
    for (r, _) in styles[first..]
        .iter()
        .take_while(|(r, _)| r.start < range.end)
    {
        cuts.extend([r.start, r.end].into_iter().filter(|&c| inside(c)));
    }
    cuts.extend(
        [marked.start, marked.end]
            .into_iter()
            .filter(|&c| inside(c)),
    );
    cuts.sort_unstable();
    cuts.dedup();
    cuts.windows(2)
        .filter(|w| w[1] > w[0])
        .map(|w| {
            let (a, b) = (w[0], w[1]);
            let i = styles.partition_point(|(r, _)| r.end <= a);
            let style = (styles.get(i))
                .filter(|(r, _)| r.start <= a)
                .map_or(Style::default(), |(_, s)| *s);
            let underline = marked.start <= a && b <= marked.end && marked.start < marked.end;
            paint.run(b - a, style, underline)
        })
        .collect()
}

impl TextInput {
    /// Turns live Markdown on or off (a text area's builder; the composer's prompt and Settings → Chat).
    pub fn markdown(mut self, on: bool) -> Self {
        self.area_mut("markdown").markdown = on;
        self
    }

    pub fn set_markdown(&mut self, on: bool, cx: &mut gpui::Context<Self>) {
        let area = self.area_mut("set_markdown");
        if area.markdown != on {
            area.markdown = on;
            cx.notify();
        }
    }

    fn area_mut(&mut self, what: &str) -> &mut super::text_area::Area {
        let area = self.area.as_mut();
        area.unwrap_or_else(|| panic!("{what} is for text areas: call auto_grow first"))
    }

    /// Whether live Markdown is on (a text area with `markdown`, not a code editor).
    pub fn is_markdown(&self) -> bool {
        self.area.as_ref().is_some_and(|a| a.markdown) && !self.is_code()
    }

    /// This frame's Markdown styles: none without `markdown`, while empty (the placeholder) or disabled.
    pub(super) fn md_styles(&self) -> Styles {
        let text = self.buffer.text();
        let Some(area) = self.area.as_ref() else {
            return Styles::default();
        };
        if !self.is_markdown() || text.is_empty() || self.is_disabled() {
            return Styles::default();
        }
        let tokens: Vec<Range<usize>> = self.buffer.spans().iter().map(|t| t.range()).collect();
        let key = (self.buffer.version(), self.buffer.head(), tokens);
        let mut cache = area.md_cache.borrow_mut();
        if let Some((at, styles)) = cache.as_ref()
            && *at == key
        {
            return styles.clone();
        }
        let styles = Rc::new(super::md_live::styles(text, key.1, &key.2));
        *cache = Some((key, styles.clone()));
        styles
    }
}
