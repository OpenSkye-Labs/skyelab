//! A code editor's lines and their soft-wrapped rows, kept in step with the text by the buffer's changes: an edit
//! wraps again only the lines it touched. Rows break where a text area's do (`text_wrap`); a tab ends on the next
//! stop counted from its row's start, as the old kit's editor widened them. `\n` ends a line, and a `\r` before it
//! belongs to the line break.

use super::text_edit::{Buffer, Change};
use super::text_wrap::wrap;
use gpui::{Pixels, px};
use std::ops::Range;

/// A line's rows (byte ranges of the line) and the width its continuation rows are indented by. A line on one row
/// keeps no list (most lines: a 2 MiB file makes no allocation per line).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Wrap {
    len: usize,
    wrapped: Vec<Range<usize>>,
    pub indent: Pixels,
    /// The whole line's width, so a new wrap width measures again only the lines wider than it.
    full: Pixels,
}

impl Wrap {
    fn one(len: usize, full: Pixels) -> Self {
        Self {
            len,
            wrapped: Vec::new(),
            indent: px(0.),
            full,
        }
    }

    pub fn count(&self) -> usize {
        self.wrapped.len().max(1)
    }

    pub fn row(&self, k: usize) -> Range<usize> {
        match self.wrapped.get(k) {
            Some(r) => r.clone(),
            None => 0..self.len,
        }
    }

    #[cfg(test)]
    pub fn rows(&self) -> Vec<Range<usize>> {
        (0..self.count()).map(|k| self.row(k)).collect()
    }
}

/// The width of a byte range of one line, tabs at their stops from the range's start.
pub(super) trait Measure {
    fn width(&mut self, line: &str, range: Range<usize>) -> Pixels;
}

#[derive(Default)]
pub(super) struct LineMap {
    /// The buffer version these lines are of, and that text's length.
    version: Option<u64>,
    len: usize,
    /// The wrap width the rows were made at.
    width: Option<Pixels>,
    starts: Vec<usize>,
    wraps: Vec<Wrap>,
    /// Rows before each line, and the total last; a hidden line has none.
    before: Vec<usize>,
    /// Lines folded away, sorted and apart.
    hidden: Vec<Range<usize>>,
}

/// Where line `line` (from 0) of `text` starts, if it has that many.
pub(super) fn nth_line_start(text: &str, line: usize) -> Option<usize> {
    match line {
        0 => Some(0),
        n => memchr::memchr_iter(b'\n', text.as_bytes())
            .nth(n - 1)
            .map(|i| i + 1),
    }
}

/// `text[start..]` up to its line break: the line's content, a `\r` before the `\n` left out.
pub(super) fn line_at(text: &str, start: usize) -> &str {
    let rest = &text[start..];
    let line = rest.find('\n').map_or(rest, |n| &rest[..n]);
    line.strip_suffix('\r').unwrap_or(line)
}

fn wrap_line(line: &str, width: Pixels, measure: &mut dyn Measure) -> Wrap {
    let full = match line {
        "" => px(0.),
        _ => measure.width(line, 0..line.len()),
    };
    wrap_measured(line, full, width, measure)
}

/// `wrap_line` for a line `full` wide.
fn wrap_measured(line: &str, full: Pixels, width: Pixels, measure: &mut dyn Measure) -> Wrap {
    if full <= width {
        return Wrap::one(line.len(), full);
    }
    let w = wrap(line, width, &[], |r| measure.width(line, r));
    let indent = if w.rows.len() > 1 && w.indent > 0 {
        measure.width(line, 0..w.indent)
    } else {
        px(0.)
    };
    if w.rows.len() < 2 {
        return Wrap::one(line.len(), full);
    }
    Wrap {
        len: line.len(),
        wrapped: w.rows,
        indent,
        full,
    }
}

/// The text before `o_lo` and after `o_hi` of the old text is the new text's before `n_lo` and after `n_hi`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Span {
    o_lo: usize,
    o_hi: usize,
    n_lo: usize,
    n_hi: usize,
}

fn merged(changes: &[Change]) -> Option<Span> {
    let mut span: Option<Span> = None;
    for c in changes {
        let (s, e) = (c.start, c.start + c.removed);
        span = Some(match span {
            None => Span {
                o_lo: s,
                o_hi: e,
                n_lo: s,
                n_hi: s + c.inserted,
            },
            Some(p) => {
                let n_lo = p.n_lo.min(s);
                let end = p.n_hi.max(e);
                Span {
                    o_lo: p.o_lo - (p.n_lo - n_lo),
                    o_hi: p.o_hi + (end - p.n_hi),
                    n_lo,
                    n_hi: end - c.removed + c.inserted,
                }
            }
        });
    }
    span
}

impl LineMap {
    /// Brings the lines to `buffer`'s text, wrapped at `width`: the lines its changes touched, or all of them when
    /// the width changed, the text was replaced or `force` (the font changed).
    pub fn sync(&mut self, buffer: &Buffer, width: Pixels, force: bool, measure: &mut dyn Measure) {
        let text = buffer.text();
        let changes = match self.version {
            Some(v) if !force && self.width == Some(width) => buffer.changes_since(v),
            _ => None,
        };
        match changes {
            Some(changes) => {
                if let Some(span) = merged(&changes) {
                    self.rewrap(text, span, width, measure);
                }
            }
            // Only the width changed (a resize): each frame of a drag must not shape the whole file again.
            None if !force && self.is_current(buffer) => self.rewidth(text, width, measure),
            None => self.rebuild(text, width, measure),
        }
        (self.version, self.len, self.width) = (Some(buffer.version()), text.len(), Some(width));
    }

    fn rebuild(&mut self, text: &str, width: Pixels, measure: &mut dyn Measure) {
        let ends = memchr::memchr_iter(b'\n', text.as_bytes()).chain(std::iter::once(text.len()));
        let lines = memchr::memchr_iter(b'\n', text.as_bytes()).count() + 1;
        (self.starts, self.wraps) = (Vec::with_capacity(lines), Vec::with_capacity(lines));
        let mut start = 0;
        for end in ends {
            self.starts.push(start);
            let line = &text[start..end];
            let content = line.strip_suffix('\r').unwrap_or(line);
            self.wraps.push(wrap_line(content, width, measure));
            start = end + 1;
        }
        self.count_from(0);
    }

    fn rewidth(&mut self, text: &str, width: Pixels, measure: &mut dyn Measure) {
        for (&start, w) in self.starts.iter().zip(&mut self.wraps) {
            if w.full > width || w.count() > 1 {
                *w = wrap_measured(line_at(text, start), w.full, width, measure);
            }
        }
        self.count_from(0);
    }

    fn rewrap(&mut self, text: &str, span: Span, width: Pixels, measure: &mut dyn Measure) {
        let a = self.line_of(span.o_lo);
        let b = self.line_of(span.o_hi);
        // Where line `b` ended (its `\n`, or the text's end), in the new text.
        let old_end = self.starts.get(b + 1).map_or(self.len, |s| s - 1);
        let new_end = old_end + span.n_hi - span.o_hi;
        let from = self.starts[a];
        let starts: Vec<usize> = std::iter::once(from)
            .chain(
                memchr::memchr_iter(b'\n', &text.as_bytes()[from..new_end]).map(|i| from + i + 1),
            )
            .collect();
        let wraps: Vec<Wrap> = (starts.iter())
            .map(|&s| wrap_line(line_at(text, s), width, measure))
            .collect();
        // In place: a keystroke in a 1 MiB file must not copy every line's start or recount every row.
        for s in &mut self.starts[b + 1..] {
            *s = *s - span.o_hi + span.n_hi;
        }
        let same_lines = starts.len() == b + 1 - a;
        self.starts.splice(a..=b, starts);
        self.wraps.splice(a..=b, wraps);
        if !same_lines {
            return self.count_from(a);
        }
        // The same lines, so the folds still cover the same ones: only these lines' rows changed.
        let old = self.before[b + 1] - self.before[a];
        let new: usize = (a..=b)
            .filter(|&n| !self.is_hidden(n))
            .map(|n| self.wraps[n].count())
            .sum();
        if new != old {
            for r in &mut self.before[b + 1..] {
                *r = *r - old + new;
            }
        }
    }

    fn count_from(&mut self, line: usize) {
        self.before.truncate(line + 1);
        if self.before.is_empty() {
            self.before.push(0);
        }
        let mut hidden = self.hidden.iter().skip_while(|h| h.end <= line).peekable();
        for (n, w) in self.wraps[line..].iter().enumerate() {
            let n = line + n;
            while hidden.next_if(|h| h.end <= n).is_some() {}
            let shown = hidden.peek().is_none_or(|h| !h.contains(&n));
            let last = *self.before.last().expect("starts at 0");
            self.before.push(last + if shown { w.count() } else { 0 });
        }
    }

    /// Folds `hidden` (line ranges, sorted and apart) away: they take no rows.
    pub fn set_hidden(&mut self, hidden: Vec<Range<usize>>) {
        if hidden != self.hidden {
            self.hidden = hidden;
            self.count_from(0);
        }
    }

    /// Whether the lines are of `buffer`'s text as it is now (they follow it at each frame).
    pub fn is_current(&self, buffer: &Buffer) -> bool {
        self.version == Some(buffer.version())
    }

    pub fn is_hidden(&self, line: usize) -> bool {
        let i = self.hidden.partition_point(|h| h.end <= line);
        self.hidden.get(i).is_some_and(|h| h.contains(&line))
    }

    /// The lines `buffer`'s text has, before a sync: the gutter's width depends on it, and the wrap on that.
    pub fn lines_of(&self, buffer: &Buffer) -> usize {
        let count = |t: &str| memchr::memchr_iter(b'\n', t.as_bytes()).count();
        let Some(v) = self.version else {
            return count(buffer.text()) + 1;
        };
        match buffer.changes_since(v) {
            Some(changes) => match merged(&changes) {
                // The lines the edit took out, and the breaks it put in: no count of the whole text per keystroke.
                Some(span) => {
                    self.lines() - (self.line_of(span.o_hi) - self.line_of(span.o_lo))
                        + count(&buffer.text()[span.n_lo..span.n_hi])
                }
                None => self.lines(),
            },
            None => count(buffer.text()) + 1,
        }
    }

    pub fn lines(&self) -> usize {
        self.starts.len()
    }

    pub fn total_rows(&self) -> usize {
        self.before.last().copied().unwrap_or(0)
    }

    /// The line holding byte `offset`.
    pub fn line_of(&self, offset: usize) -> usize {
        self.starts
            .partition_point(|&s| s <= offset)
            .saturating_sub(1)
    }

    pub fn line_start(&self, line: usize) -> usize {
        self.starts[line]
    }

    pub fn wrap(&self, line: usize) -> &Wrap {
        &self.wraps[line]
    }

    /// The line row `r` belongs to, and which of its rows it is.
    pub fn line_of_row(&self, r: usize) -> (usize, usize) {
        let line = self.before.partition_point(|&b| b <= r).saturating_sub(1);
        let line = line.min(self.lines() - 1);
        (line, r - self.before[line])
    }

    /// The row byte `offset` is on; at a soft wrap the later row (`Lines::row_of` keeps `line_end`); in a fold, the
    /// last row before it.
    pub fn row_of(&self, offset: usize) -> usize {
        let line = self.line_of(offset);
        if self.is_hidden(line) {
            return self.before[line].saturating_sub(1);
        }
        let local = offset - self.starts[line];
        let w = &self.wraps[line];
        let k = (0..w.count())
            .take_while(|&k| w.row(k).start <= local)
            .count()
            .saturating_sub(1);
        self.before[line] + k
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text_edit::Intent;

    /// Every character 1 px wide, a tab to the next multiple of 4 from the range's start.
    struct Fixed;
    impl Measure for Fixed {
        fn width(&mut self, line: &str, range: Range<usize>) -> Pixels {
            let mut x = 0.;
            for c in line[range].chars() {
                x = if c == '\t' {
                    (x / 4f32).floor() * 4. + 4.
                } else {
                    x + 1.
                };
            }
            px(x)
        }
    }

    fn rows(map: &LineMap) -> Vec<(usize, Vec<Range<usize>>)> {
        (0..map.lines())
            .map(|l| (map.line_start(l), map.wrap(l).rows()))
            .collect()
    }

    fn row_lines(map: &LineMap) -> Vec<(usize, usize)> {
        (0..map.total_rows()).map(|r| map.line_of_row(r)).collect()
    }

    #[test]
    fn edits_rewrap_only_what_they_touch_and_match_a_rebuild() {
        let mut b = Buffer::default();
        b.set_text("one two three four\r\nfive\n\nsix seven");
        let mut map = LineMap::default();
        map.sync(&b, px(9.), false, &mut Fixed);
        assert_eq!(map.lines(), 4);
        assert_eq!(
            map.wrap(0).rows(),
            [0..8, 8..14, 14..18],
            "the \\r is not drawn"
        );
        let edits: [(Range<usize>, &str); 5] = [
            (4..4, "x\ny "),
            (0..3, ""),
            (20..26, "\n\n"),
            (2..2, "abcdefghijklmnop"),
            (5..30, "z"),
        ];
        for (range, new) in edits {
            let end = range.end.min(b.text().len());
            b.replace(range.start.min(end)..end, new, Intent::Atomic);
            let predicted = map.lines_of(&b);
            map.sync(&b, px(9.), false, &mut Fixed);
            let mut fresh = LineMap::default();
            fresh.sync(&b, px(9.), true, &mut Fixed);
            assert_eq!(rows(&map), rows(&fresh), "after {new:?} in {:?}", b.text());
            assert_eq!(predicted, fresh.lines(), "lines before the sync");
            assert_eq!(row_lines(&map), row_lines(&fresh), "rows before each line");
        }
        assert!(b.undo() && b.undo());
        map.sync(&b, px(9.), false, &mut Fixed);
        let mut fresh = LineMap::default();
        fresh.sync(&b, px(9.), true, &mut Fixed);
        assert_eq!(rows(&map), rows(&fresh));
    }

    #[test]
    fn rows_and_lines_map_both_ways() {
        let mut b = Buffer::default();
        b.set_text("aaaa aaaa aaaa\nb\n");
        let mut map = LineMap::default();
        map.sync(&b, px(6.), false, &mut Fixed);
        assert_eq!(map.total_rows(), 5);
        assert_eq!(map.line_of_row(2), (0, 2));
        assert_eq!(map.line_of_row(3), (1, 0));
        assert_eq!(map.row_of(10), 2);
        assert_eq!(map.row_of(15), 3);
        assert_eq!(map.row_of(17), 4, "the empty last line");
    }

    #[test]
    fn hidden_lines_take_no_rows() {
        let mut b = Buffer::default();
        b.set_text("a {\nbbbb bbbb\nc\n}\nd");
        let mut map = LineMap::default();
        map.sync(&b, px(6.), false, &mut Fixed);
        assert_eq!(map.total_rows(), 6);
        let fold: Range<usize> = 1..3;
        map.set_hidden(vec![fold.clone()]);
        assert_eq!(map.total_rows(), 3);
        assert_eq!(map.line_of_row(0), (0, 0));
        assert_eq!(
            map.line_of_row(1),
            (3, 0),
            "the closing line follows the header"
        );
        assert_eq!(map.line_of_row(2), (4, 0));
        assert_eq!(map.row_of(6), 0, "inside the fold: the header's row");
        assert_eq!(map.row_of(17), 1);
        b.replace(18..18, "x\ny", crate::text_edit::Intent::Atomic);
        map.sync(&b, px(6.), false, &mut Fixed);
        assert_eq!(
            map.total_rows(),
            4,
            "an edit below keeps the fold's rows out"
        );
        // Lines that wrap more or less, after the fold and inside it, keep the same lines: compare with a fresh map.
        for (at, new) in [(19, " dddd dddd"), (6, " bb bb"), (0, "a a a a a ")] {
            b.replace(at..at, new, crate::text_edit::Intent::Atomic);
            map.sync(&b, px(6.), false, &mut Fixed);
            let mut fresh = LineMap::default();
            fresh.sync(&b, px(6.), true, &mut Fixed);
            fresh.set_hidden(vec![fold.clone()]);
            assert_eq!(
                row_lines(&map),
                row_lines(&fresh),
                "after {new:?} in {:?}",
                b.text()
            );
        }
    }

    /// Counts the measures it makes.
    struct Counted(usize);
    impl Measure for Counted {
        fn width(&mut self, line: &str, range: Range<usize>) -> Pixels {
            self.0 += 1;
            Fixed.width(line, range)
        }
    }

    #[test]
    fn a_new_width_measures_only_the_lines_wider_than_it() {
        let mut b = Buffer::default();
        b.set_text("aaaa aaaa aaaa\nb\ncc\n\nd d d d d d d d");
        let mut map = LineMap::default();
        map.sync(&b, px(20.), false, &mut Counted(0));
        let mut seen = Counted(0);
        for width in [6., 10., 30., 6.] {
            map.sync(&b, px(width), false, &mut seen);
            let mut fresh = LineMap::default();
            fresh.sync(&b, px(width), true, &mut Fixed);
            assert_eq!(rows(&map), rows(&fresh), "at {width}");
            assert_eq!(row_lines(&map), row_lines(&fresh), "at {width}");
        }
        // The two long lines wrap at 6 and 10, and go back to one row at 30; "b" and "cc" are never measured again.
        let mut wide = Counted(0);
        map.sync(&b, px(40.), false, &mut wide);
        assert_eq!(wide.0, 0, "every line fits at 40: nothing shaped");
        assert!(seen.0 > 0);
    }
}
