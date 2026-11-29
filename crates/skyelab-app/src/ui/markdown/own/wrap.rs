//! Where an inline flow's lines break, as the engine breaks them: hard lines at `\n`; within one, GPUI's line wrapper
//! over the text with each inline code span entering as a measured piece; a line wider than the wrap once shaped
//! is wrapped again tighter; a rest that fits stays whole; closing punctuation and spaces after a chip hang on it.

use super::flow::{Item, TextItem};
use super::text::{Run, text_runs};
use gpui::{
    IndentAdjustment, LineFragment, Pixels, ShapedLine, SharedString, Size, TextRun, TextStyle,
    Window, px,
};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation as _;

/// Inline code's size relative to the text around it.
pub(super) const CODE_SCALE: f32 = 0.875;
/// The room on each side of an inline code span's text.
pub(super) const CODE_INSET: Pixels = px(4.);

/// The items laid end to end (an image takes one byte), with each text item's runs of one font size.
pub(super) struct Items<'a> {
    pub items: &'a [Item],
    starts: Vec<usize>,
    sizes: Vec<Vec<(Range<usize>, f32)>>,
}

impl<'a> Items<'a> {
    pub fn new(items: &'a [Item], font_size: Pixels) -> Self {
        let mut starts = vec![0];
        for item in items {
            starts.push(starts[starts.len() - 1] + item.len());
        }
        let sizes = items
            .iter()
            .map(|item| match item {
                Item::Text(t) => size_ranges(t.text.len(), &t.runs, font_size),
                Item::Image(_) => Vec::new(),
            })
            .collect();
        Self {
            items,
            starts,
            sizes,
        }
    }

    pub fn len(&self) -> usize {
        self.starts[self.items.len()]
    }

    /// The items `range` reaches, with their index and their range in the flow.
    pub fn over(
        &self,
        range: &Range<usize>,
    ) -> impl Iterator<Item = (usize, &'a Item, Range<usize>)> {
        let first = self.starts[1..].partition_point(|end| *end <= range.start);
        let (items, end) = (self.items, range.end);
        (first..items.len())
            .map(move |ix| (ix, &items[ix], self.starts[ix]..self.starts[ix + 1]))
            .take_while(move |(_, _, item)| item.start < end)
    }

    /// The pieces of text item `ix` within `local` (its own offsets), each in one font size: range and scale.
    pub fn segments(&self, ix: usize, local: Range<usize>) -> Vec<(Range<usize>, f32)> {
        self.sizes[ix]
            .iter()
            .filter_map(|(r, scale)| {
                let (s, e) = (local.start.max(r.start), local.end.min(r.end));
                (s < e).then_some((s..e, *scale))
            })
            .collect()
    }
}

fn scale(run: &Run, font_size: Pixels) -> f32 {
    if run.code {
        font_size * CODE_SCALE / font_size
    } else {
        1.
    }
}

/// Contiguous ranges of one font size and kind: GPUI shapes a line in one size, so each is shaped on its own.
fn size_ranges(
    len: usize,
    runs: &[(Range<usize>, Run)],
    font_size: Pixels,
) -> Vec<(Range<usize>, f32)> {
    let mut out: Vec<(Range<usize>, f32, bool)> = Vec::new();
    let mut push = |range: Range<usize>, scale: f32, code: bool| {
        if range.is_empty() {
            return;
        }
        match out.last_mut() {
            Some((last, s, c)) if *s == scale && *c == code && last.end == range.start => {
                last.end = range.end
            }
            _ => out.push((range, scale, code)),
        }
    };
    let mut cursor = 0;
    for (range, run) in runs {
        push(cursor..range.start, 1., false);
        push(range.clone(), scale(run, font_size), run.code);
        cursor = range.end;
    }
    push(cursor..len, 1., false);
    out.into_iter().map(|(r, s, _)| (r, s)).collect()
}

/// The side inset of a piece holding `runs`: inline code's, or none.
pub(super) fn inset(runs: &[(Range<usize>, Run)]) -> Pixels {
    if runs.iter().any(|(_, r)| r.code) {
        CODE_INSET
    } else {
        Pixels::ZERO
    }
}

/// `ranges` clipped to `start..end` and moved to start there.
pub(super) fn slice<T: Clone>(
    ranges: &[(Range<usize>, T)],
    start: usize,
    end: usize,
) -> Vec<(Range<usize>, T)> {
    ranges
        .iter()
        .filter_map(|(r, v)| {
            let (s, e) = (r.start.max(start), r.end.min(end));
            (s < e).then(|| (s - start..e - start, v.clone()))
        })
        .collect()
}

pub(super) fn shape(
    text: &str,
    font_size: Pixels,
    runs: &[TextRun],
    window: &Window,
) -> ShapedLine {
    window
        .text_system()
        .shape_line(SharedString::from(text.to_owned()), font_size, runs, None)
}

/// A piece of a hard line as it is drawn: text shaped in its size, or an image's fixed width. Flow offsets.
enum Span {
    Text {
        range: Range<usize>,
        line: Box<ShapedLine>,
        padding: Pixels,
        glyphs: Option<Vec<(usize, Pixels)>>,
    },
    Fixed {
        range: Range<usize>,
        width: Pixels,
    },
}

impl Span {
    /// What the span adds to `range`'s width: its glyphs' advance there plus its padding, or its width when inside.
    fn width_in(&self, range: &Range<usize>) -> Pixels {
        match self {
            Span::Text {
                range: own,
                line,
                padding,
                glyphs,
            } => {
                let (s, e) = (range.start.max(own.start), range.end.min(own.end));
                if s >= e {
                    return Pixels::ZERO;
                }
                let x = |index: usize| match glyphs {
                    Some(g) => g
                        .get(g.partition_point(|(i, _)| *i < index))
                        .map_or(line.width(), |(_, x)| *x),
                    None => line.x_for_index(index),
                };
                x(e - own.start) - x(s - own.start) + *padding
            }
            Span::Fixed { range: own, width } => {
                if range.start <= own.start && own.end <= range.end {
                    *width
                } else {
                    Pixels::ZERO
                }
            }
        }
    }
}

fn width(spans: &[Span], range: Range<usize>) -> Pixels {
    spans.iter().map(|s| s.width_in(&range)).sum()
}

fn spans(
    items: &Items,
    images: &[Option<Size<Pixels>>],
    style: &TextStyle,
    hard: &Range<usize>,
    window: &Window,
) -> Vec<Span> {
    let font_size = style.font_size.to_pixels(window.rem_size());
    let mut out = Vec::new();
    for (ix, item, range) in items.over(hard) {
        match item {
            Item::Text(t) => {
                let local = hard.start.max(range.start) - range.start
                    ..hard.end.min(range.end) - range.start;
                for (seg, scale) in items.segments(ix, local) {
                    let runs = slice(&t.runs, seg.start, seg.end);
                    let line = shape(
                        &t.text[seg.clone()],
                        font_size * scale,
                        &text_runs(seg.len(), style, &runs),
                        window,
                    );
                    let glyphs: Vec<(usize, Pixels)> = line
                        .runs
                        .iter()
                        .flat_map(|r| &r.glyphs)
                        .map(|g| (g.index, g.position.x))
                        .collect();
                    out.push(Span::Text {
                        range: range.start + seg.start..range.start + seg.end,
                        padding: inset(&runs) * 2.,
                        glyphs: glyphs.is_sorted_by_key(|(i, _)| *i).then_some(glyphs),
                        line: Box::new(line),
                    });
                }
            }
            Item::Image(_) => {
                if let Some(size) = images[ix] {
                    out.push(Span::Fixed {
                        range,
                        width: size.width,
                    });
                }
            }
        }
    }
    out
}

/// The wrapper's pieces for `range` of `text`: text as it is, each inline code run (another family) measured.
/// A run wider than the line goes in word by word, and a word wider than the line grapheme by grapheme.
fn push_pieces<'a>(
    out: &mut Vec<(usize, LineFragment<'a>)>,
    at: usize,
    item: &'a TextItem,
    range: Range<usize>,
    style: &TextStyle,
    wrap: Pixels,
    window: &Window,
) {
    let (text, runs) = (item.text.as_str(), &item.runs);
    let font_size = style.font_size.to_pixels(window.rem_size());
    let mut cursor = range.start;
    for (r, run) in runs
        .iter()
        .filter(|(r, _)| r.end > range.start && r.start < range.end)
    {
        let (s, e) = (r.start.max(cursor), r.end.min(range.end));
        if run.family.is_none() || s >= e {
            continue;
        }
        if cursor < s {
            out.push((at + cursor, LineFragment::text(&text[cursor..s])));
        }
        let size = font_size * scale(run, font_size);
        let measure = |t: &str| {
            let runs = text_runs(t.len(), style, &[(0..t.len(), run.clone())]);
            window.text_system().layout_line(t, size, &runs, None).width
        };
        let padding = if run.code {
            CODE_INSET * 2.
        } else {
            Pixels::ZERO
        };
        let span = &text[s..e];
        let full = measure(span) + padding;
        if full <= wrap {
            out.push((at + s, LineFragment::element(full, span.len())));
        } else {
            let mut off = s;
            for word in span.split_word_bounds() {
                let w = measure(word);
                if w + padding <= wrap {
                    out.push((at + off, LineFragment::element(w, word.len())));
                    off += word.len();
                } else {
                    for g in word.graphemes(true) {
                        out.push((at + off, LineFragment::element(measure(g), g.len())));
                        off += g.len();
                    }
                }
            }
        }
        cursor = e;
    }
    if cursor < range.end {
        out.push((at + cursor, LineFragment::text(&text[cursor..range.end])));
    }
}

fn piece_len(f: &LineFragment) -> usize {
    match f {
        LineFragment::Text { text } => text.len(),
        LineFragment::Element { len_utf8, .. } => *len_utf8,
    }
}

/// Where a line starting at `start` wraps at `width`; `end` when the rest fits.
// shortcut: hands the wrapper the whole rest of the hard line, where the engine hands it a reach of 256 bytes then
// twice the last line (which it documents as never moving a break); port the reach if a sweep or perf asks.
fn next_wrap(
    pieces: &[(usize, LineFragment)],
    wrapper: &mut gpui::LineWrapperHandle,
    width: Pixels,
    start: usize,
    end: usize,
) -> usize {
    let input: Vec<LineFragment> = pieces
        .iter()
        .filter(|(at, f)| at + piece_len(f) > start)
        .map(|(at, f)| match f {
            LineFragment::Text { text } if *at < start => LineFragment::text(&text[start - at..]),
            LineFragment::Text { text } => LineFragment::text(text),
            LineFragment::Element { width, len_utf8 } => LineFragment::element(*width, *len_utf8),
        })
        .collect();
    wrapper
        .wrap_line(&input, width, IndentAdjustment::SameIndent)
        .next()
        .map_or(end, |b| (start + b.ix).min(end))
}

/// How much past a break at `ix` hangs on its line: up to two closing marks, if a space or the end follows them,
/// and the spaces after.
fn hanging_len(items: &Items, ix: usize, end: usize) -> usize {
    let Some((_, Item::Text(t), item)) = items.over(&(ix..end)).next() else {
        return 0;
    };
    if ix == item.start {
        return 0;
    }
    let rest = &t.text[ix - item.start..end.min(item.end) - item.start];
    let marks: usize = rest
        .chars()
        .take(2)
        .take_while(|c| {
            matches!(
                c,
                '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '}' | '\u{201D}' | '\u{2019}'
            )
        })
        .map(char::len_utf8)
        .sum();
    let after = &rest[marks..];
    if after.starts_with(|c: char| !c.is_whitespace()) {
        return 0;
    }
    marks + after.len() - after.trim_start_matches(' ').len()
}

/// `at` moved up to the next character start of the text it falls in. A break the wrapper finds after a line that
/// started inside a measured chip (a chip whose text starts with a hanging mark) is off by that many bytes; where
/// that lands inside a character the engine panics (gpui-base 0.11 inline_flow.rs:1647), ours breaks after it.
fn on_char(items: &Items, at: usize) -> usize {
    match items.over(&(at..at + 1)).next() {
        Some((_, Item::Text(t), item)) => {
            let mut local = at - item.start;
            while !t.text.is_char_boundary(local) {
                local += 1;
            }
            item.start + local
        }
        _ => at,
    }
}

/// The flow's lines, as flow ranges (an empty one for an empty hard line).
pub(super) fn line_ranges(
    items: &Items,
    images: &[Option<Size<Pixels>>],
    style: &TextStyle,
    wrap: Option<Pixels>,
    window: &Window,
) -> Vec<Range<usize>> {
    let mut hard = Vec::new();
    let mut start = 0;
    for (ix, item) in items.items.iter().enumerate() {
        if let Item::Text(t) = item {
            for (nl, _) in t.text.match_indices('\n') {
                hard.push(start..items.starts[ix] + nl);
                start = items.starts[ix] + nl + 1;
            }
        }
    }
    hard.push(start..items.len());
    let Some(wrap) = wrap else {
        return hard;
    };
    let font_size = style.font_size.to_pixels(window.rem_size());
    let mut wrapper = window.text_system().line_wrapper(style.font(), font_size);
    let mut out = Vec::new();
    for line in hard {
        if line.is_empty() {
            out.push(line);
            continue;
        }
        let mut pieces = Vec::new();
        for (ix, item, range) in items.over(&line) {
            match item {
                Item::Text(t) => {
                    let (s, e) = (
                        line.start.max(range.start) - range.start,
                        line.end.min(range.end) - range.start,
                    );
                    if s < e {
                        push_pieces(&mut pieces, range.start, t, s..e, style, wrap, window);
                    }
                }
                Item::Image(_) => {
                    if line.start <= range.start && range.end <= line.end {
                        let w = images[ix].map_or(Pixels::ZERO, |s| s.width);
                        pieces.push((range.start, LineFragment::element(w, 1)));
                    }
                }
            }
        }
        let spans = spans(items, images, style, &line, window);
        let mut start = line.start;
        while start < line.end {
            let mut budget = wrap;
            let mut end = next_wrap(&pieces, &mut wrapper, budget, start, line.end);
            let mut overflow = width(&spans, start..end) - wrap;
            let mut step = overflow;
            while overflow > Pixels::ZERO {
                budget -= step.max(px(0.5));
                if budget <= Pixels::ZERO {
                    break;
                }
                let tighter = next_wrap(&pieces, &mut wrapper, budget, start, line.end);
                if tighter < end {
                    end = tighter;
                    overflow = width(&spans, start..end) - wrap;
                    step = overflow;
                } else {
                    step *= 2.;
                }
            }
            if end < line.end && width(&spans, start..line.end) <= wrap {
                end = line.end;
            }
            end = on_char(items, end);
            if end > start && end < line.end {
                end = on_char(items, end + hanging_len(items, end, line.end));
            }
            // The wrapper never breaks before a line's first piece; a line that would hold nothing takes the rest.
            if end <= start {
                end = line.end;
            }
            out.push(start..end);
            start = end;
        }
    }
    out
}
