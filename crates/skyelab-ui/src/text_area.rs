//! A multi-line [`super::TextInput`]: its settings, its scroll, and the rows its last frame drew, which answer the
//! keys, the mouse and the input method by position. Drawn by `text_area_element`.

use super::ScrollbarHandle;
use gpui::{Bounds, Pixels, Point, ShapedLine, Size, point, px};
use std::{cell::RefCell, ops::Range, rc::Rc};

/// Kept free after the text: rows wrap this much short of the field's width (as the old kit's textarea did).
pub(super) const RIGHT_MARGIN: Pixels = px(10.);

#[derive(Default)]
struct ScrollState {
    /// The padded box the scrollbar covers.
    viewport: Bounds<Pixels>,
    /// The text's own box height (the padding left out) and the rows' height.
    shown: Pixels,
    rows: Pixels,
    /// How far the text is scrolled down, at least 0.
    y: Pixels,
}

impl ScrollState {
    /// The scrollbar measures in the padded box: the rows and the offset grow by it, so its thumb has the
    /// shown/rows proportion and travel the old kit's textarea gave it.
    fn scale(&self) -> f32 {
        if self.shown > px(0.) {
            self.viewport.size.height / self.shown
        } else {
            1.
        }
    }
}

/// The vertical scroll, shared with the scrollbar drawn over the field.
#[derive(Clone, Default)]
pub(super) struct Scroll(Rc<RefCell<ScrollState>>);

impl Scroll {
    pub fn y(&self) -> Pixels {
        self.0.borrow().y
    }

    /// Scrolls to `y`, held inside the content; whether it moved.
    pub fn set_y(&self, y: Pixels) -> bool {
        let mut s = self.0.borrow_mut();
        let max = (s.rows - s.shown).max(px(0.));
        let y = y.clamp(px(0.), max);
        std::mem::replace(&mut s.y, y) != y
    }

    pub fn update(&self, viewport: Bounds<Pixels>, shown: Pixels, rows: Pixels) {
        let mut s = self.0.borrow_mut();
        (s.viewport, s.shown, s.rows) = (viewport, shown, rows);
    }

    pub fn overflows(&self) -> bool {
        let s = self.0.borrow();
        s.rows > s.shown
    }
}

impl ScrollbarHandle for Scroll {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        self.0.borrow().viewport
    }

    fn offset(&self) -> Point<Pixels> {
        let s = self.0.borrow();
        point(px(0.), -s.y * s.scale())
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        let scale = self.0.borrow().scale();
        self.set_y(-offset.y / scale);
    }

    fn content_size(&self) -> Size<Pixels> {
        let s = self.0.borrow();
        Size::new(s.viewport.size.width, s.rows * s.scale())
    }
}

pub(super) struct Area {
    pub min_rows: usize,
    pub max_rows: usize,
    pub submit_on_enter: bool,
    pub scroll: Scroll,
    /// Rows and their places in the last frame.
    pub lines: Option<Lines>,
    /// The x a run of Up/Down keys keeps to, from the text's left edge.
    pub goal_x: Option<Pixels>,
    /// And the column in its line (a code editor moves to rows off the view by it).
    pub goal_column: Option<usize>,
    /// The caret sits at the end of its row, not the start of the next, where a soft wrap shares one offset.
    pub line_end: bool,
    /// A submitting Enter propagated: the platform's text for that keystroke is not a new line.
    pub swallow_newline: bool,
    /// Live Markdown: styled runs and the Markdown keys (`md_live`, `md_keys`).
    pub markdown: bool,
    /// The last styles parsed, for the text version, caret and tokens they were parsed at: layout measures and
    /// prepaint draws in the same frame, and a blink redraws, without parsing again.
    pub md_cache: std::cell::RefCell<Option<super::text_area_md::Parsed>>,
}

impl Area {
    pub fn new(min_rows: usize, max_rows: usize) -> Self {
        Self {
            min_rows: min_rows.max(1),
            max_rows: max_rows.max(min_rows.max(1)),
            submit_on_enter: false,
            scroll: Scroll::default(),
            lines: None,
            goal_x: None,
            goal_column: None,
            line_end: false,
            swallow_newline: false,
            markdown: false,
            md_cache: Default::default(),
        }
    }
}

/// Part of a row: shaped text, a tab (`tab`, no shaped line), or an inline token's box (`line` is `None`).
pub(super) struct Piece {
    /// Bytes of the whole text.
    pub range: Range<usize>,
    /// From the row's start.
    pub x: Pixels,
    pub width: Pixels,
    pub line: Option<ShapedLine>,
    pub tab: bool,
}

impl Piece {
    fn x_of(&self, offset: usize) -> Pixels {
        match &self.line {
            Some(line) => self.x + line.x_for_index(offset - self.range.start),
            None if offset <= self.range.start => self.x,
            None => self.x + self.width,
        }
    }

    fn offset_for_x(&self, x: Pixels) -> usize {
        match &self.line {
            Some(line) => self.range.start + line.closest_index_for_x(x - self.x),
            None if x < self.x + self.width / 2. => self.range.start,
            None => self.range.end,
        }
    }
}

pub(super) struct Row {
    /// Bytes of the whole text.
    pub range: Range<usize>,
    /// Continuation rows start after the paragraph's leading spaces.
    pub x: Pixels,
    /// At least one; in order.
    pub pieces: Vec<Piece>,
}

impl Row {
    /// The piece `offset` is drawn in: the first that holds it.
    fn piece_at(&self, offset: usize) -> &Piece {
        self.pieces
            .iter()
            .find(|p| offset <= p.range.end)
            .unwrap_or_else(|| self.pieces.last().expect("a row has a piece"))
    }

    pub fn width(&self) -> Pixels {
        self.pieces.last().map_or(px(0.), |p| p.x + p.width)
    }
}

pub(super) struct Lines {
    /// The buffer's version drawn, and whether it was empty (the placeholder shows).
    pub version: u64,
    pub empty: bool,
    /// The rows built: `first..first + rows.len()` of `total` (a code editor builds only those around the view).
    pub rows: Vec<Row>,
    pub first: usize,
    pub total: usize,
    /// Where the rows show: the text's box inside the field's padding.
    pub bounds: Bounds<Pixels>,
    pub line_height: Pixels,
    pub scroll_y: Pixels,
    pub caret: Option<Bounds<Pixels>>,
    /// How far a selected line break shows past its row's text.
    pub line_break: Pixels,
}

impl Lines {
    /// Row `r` (of all rows), held to the ones built.
    pub fn row(&self, r: usize) -> &Row {
        let i = r.saturating_sub(self.first).min(self.rows.len() - 1);
        &self.rows[i]
    }

    /// Whether `offset` is on a row built (every row of a text area, those around the view of a code editor).
    pub fn holds(&self, offset: usize) -> bool {
        self.row(self.first).range.start <= offset
            && offset <= self.row(self.last_built()).range.end
    }

    /// The last row built.
    pub fn last_built(&self) -> usize {
        self.first + self.rows.len() - 1
    }

    /// Whether row `r` continues row `r - 1`'s paragraph (a soft wrap, not a line break).
    fn continues(&self, r: usize) -> bool {
        r > self.first
            && r <= self.last_built()
            && self.row(r - 1).range.end == self.row(r).range.start
    }

    /// The row `offset` is drawn on; at a soft wrap, `line_end` keeps it on the earlier row.
    pub fn row_of(&self, offset: usize, line_end: bool) -> usize {
        let r = self.first
            + self
                .rows
                .partition_point(|row| row.range.start <= offset)
                .saturating_sub(1);
        if line_end && self.continues(r) && self.row(r).range.start == offset {
            r - 1
        } else {
            r
        }
    }

    /// The window y of row `r`'s top.
    pub fn top(&self, r: usize) -> Pixels {
        self.bounds.top() - self.scroll_y + self.line_height * r as f32
    }

    /// The x of `offset` on row `r`, from the text's left edge.
    pub fn x_in(&self, r: usize, offset: usize) -> Pixels {
        let row = self.row(r);
        let at = offset.clamp(row.range.start, row.range.end);
        row.x + row.piece_at(at).x_of(at)
    }

    /// The top left of the caret at `offset`, in the window.
    pub fn place(&self, offset: usize, line_end: bool) -> Point<Pixels> {
        let r = self.row_of(offset, line_end);
        point(self.bounds.left() + self.x_in(r, offset), self.top(r))
    }

    /// The input method's box for `range`: on the start's row, from the start to the end's x, at least 1 px wide.
    pub fn range_bounds(&self, range: &Range<usize>) -> Bounds<Pixels> {
        let (a, b) = (self.place(range.start, false), self.place(range.end, false));
        let right = if b.x <= a.x { a.x + px(1.) } else { b.x };
        Bounds::from_corners(a, point(right, a.y + self.line_height))
    }

    /// Each row's part of `range`, as the selection is filled. A token draws its own selected look, so the fill
    /// stops at its edges.
    pub fn row_boxes(&self, range: &Range<usize>) -> Vec<Bounds<Pixels>> {
        let first = self.row_of(range.start, false);
        let last = self.row_of(range.end, true);
        let mut out = Vec::new();
        for r in first..=last {
            let row = self.row(r);
            let (from, to) = (
                range.start.max(row.range.start),
                range.end.min(row.range.end),
            );
            let mut spans: Vec<(Pixels, Pixels)> = Vec::new();
            for p in &row.pieces {
                let (a, b) = (from.max(p.range.start), to.min(p.range.end));
                if (p.line.is_some() || p.tab) && (a < b || (a == b && p.range.is_empty())) {
                    spans.push((row.x + p.x_of(a), row.x + p.x_of(b)));
                }
            }
            if range.end > row.range.end && !self.continues(r + 1) {
                let end = row.x + row.width();
                match spans.last_mut() {
                    Some(last) if last.1 == end => last.1 += self.line_break,
                    _ => spans.push((end, end + self.line_break)),
                }
            }
            let left = self.bounds.left();
            out.extend(spans.into_iter().map(|(a, b)| {
                Bounds::from_corners(
                    point(left + a, self.top(r)),
                    point(left + b, self.top(r) + self.line_height),
                )
            }));
        }
        out.retain(|b| b.size.width > px(0.));
        out
    }

    /// The token drawn under a window point: its bytes.
    pub fn token_at(&self, at: Point<Pixels>) -> Option<Range<usize>> {
        let y = at.y - self.bounds.top() + self.scroll_y;
        if y < px(0.) || self.empty {
            return None;
        }
        let r = ((y / self.line_height).floor() as usize).checked_sub(self.first)?;
        let row = self.rows.get(r)?;
        let x = at.x - self.bounds.left() - row.x;
        row.pieces
            .iter()
            .find(|p| p.line.is_none() && !p.tab && p.x <= x && x < p.x + p.width)
            .map(|p| p.range.clone())
    }

    /// The offset nearest a window point, and whether it is the end of a soft-wrapped row.
    pub fn offset_at(&self, at: Point<Pixels>) -> (usize, bool) {
        if self.empty {
            return (0, false);
        }
        let y = at.y - self.bounds.top() + self.scroll_y;
        let r =
            ((y / self.line_height).floor().max(0.) as usize).clamp(self.first, self.last_built());
        self.offset_in_row(r, at.x - self.bounds.left())
    }

    /// The offset nearest `x` (from the text's left edge) on row `r`.
    pub fn offset_in_row(&self, r: usize, x: Pixels) -> (usize, bool) {
        let row = self.row(r);
        let x = x - row.x;
        let piece = row
            .pieces
            .iter()
            .find(|p| x < p.x + p.width)
            .unwrap_or_else(|| row.pieces.last().expect("a row has a piece"));
        let at = piece.offset_for_x(x);
        let line_end = at == row.range.end && self.continues(r + 1);
        (at, line_end)
    }

    pub fn content_height(&self) -> Pixels {
        self.line_height * self.total as f32
    }

    /// Whole rows that fit the text's box, at least one.
    pub fn page(&self) -> usize {
        ((self.bounds.size.height / self.line_height) as usize).max(1)
    }
}
