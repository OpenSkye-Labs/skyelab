//! A multi-line [`super::TextInput`]: its settings, its scroll, and the rows its last frame drew, which answer the
//! keys, the mouse and the input method by position. Drawn by `text_area_element`.

use gpui::{Bounds, Pixels, Point, ShapedLine, Size, point, px};
use gpui_base::ScrollbarHandle;
use std::{cell::RefCell, ops::Range, rc::Rc};

/// Kept free after the text: rows wrap this much short of the field's width (as gpui-base's textarea did).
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
    /// shown/rows proportion and travel gpui-base's textarea gave it.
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
    /// The caret sits at the end of its row, not the start of the next, where a soft wrap shares one offset.
    pub line_end: bool,
    /// A submitting Enter propagated: the platform's text for that keystroke is not a new line.
    pub swallow_newline: bool,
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
            line_end: false,
            swallow_newline: false,
        }
    }
}

pub(super) struct Row {
    /// Bytes of the whole text.
    pub range: Range<usize>,
    /// Continuation rows start after the paragraph's leading spaces.
    pub x: Pixels,
    pub line: ShapedLine,
}

pub(super) struct Lines {
    /// The text drawn (empty while the placeholder shows).
    pub text: String,
    pub rows: Vec<Row>,
    /// Where the rows show: the text's box inside the field's padding.
    pub bounds: Bounds<Pixels>,
    pub line_height: Pixels,
    pub scroll_y: Pixels,
    pub caret: Option<Bounds<Pixels>>,
}

impl Lines {
    /// Whether row `r` continues row `r - 1`'s paragraph (a soft wrap, not a line break).
    fn continues(&self, r: usize) -> bool {
        r > 0 && r < self.rows.len() && self.rows[r - 1].range.end == self.rows[r].range.start
    }

    /// The row `offset` is drawn on; at a soft wrap, `line_end` keeps it on the earlier row.
    pub fn row_of(&self, offset: usize, line_end: bool) -> usize {
        let r = self
            .rows
            .partition_point(|row| row.range.start <= offset)
            .saturating_sub(1);
        if line_end && self.continues(r) && self.rows[r].range.start == offset {
            r - 1
        } else {
            r
        }
    }

    fn top(&self, r: usize) -> Pixels {
        self.bounds.top() - self.scroll_y + self.line_height * r as f32
    }

    /// The x of `offset` on row `r`, from the text's left edge.
    pub fn x_in(&self, r: usize, offset: usize) -> Pixels {
        let row = &self.rows[r];
        let at = offset.clamp(row.range.start, row.range.end) - row.range.start;
        row.x
            + row
                .line
                .x_for_index(if self.text.is_empty() { 0 } else { at })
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

    /// Each row's part of `range`, as the selection is filled.
    pub fn row_boxes(&self, range: &Range<usize>) -> Vec<Bounds<Pixels>> {
        let first = self.row_of(range.start, false);
        let last = self.row_of(range.end, true);
        (first..=last)
            .map(|r| {
                let row = &self.rows[r];
                let from = self.x_in(r, range.start.max(row.range.start));
                let mut to = self.x_in(r, range.end.min(row.range.end));
                // A selected line break shows a quarter row height past the row's text.
                if range.end > row.range.end && !self.continues(r + 1) {
                    to += self.line_height / 4.;
                }
                let left = self.bounds.left();
                Bounds::from_corners(
                    point(left + from, self.top(r)),
                    point(left + to, self.top(r) + self.line_height),
                )
            })
            .filter(|b| b.size.width > px(0.))
            .collect()
    }

    /// The offset nearest a window point, and whether it is the end of a soft-wrapped row.
    pub fn offset_at(&self, at: Point<Pixels>) -> (usize, bool) {
        if self.text.is_empty() {
            return (0, false);
        }
        let y = at.y - self.bounds.top() + self.scroll_y;
        let r = ((y / self.line_height).floor().max(0.) as usize).min(self.rows.len() - 1);
        self.offset_in_row(r, at.x - self.bounds.left())
    }

    /// The offset nearest `x` (from the text's left edge) on row `r`.
    pub fn offset_in_row(&self, r: usize, x: Pixels) -> (usize, bool) {
        let row = &self.rows[r];
        let at = row.range.start + row.line.closest_index_for_x(x - row.x);
        let line_end = at == row.range.end && self.continues(r + 1);
        (at, line_end)
    }

    pub fn content_height(&self) -> Pixels {
        self.line_height * self.rows.len() as f32
    }

    /// Whole rows that fit the text's box, at least one.
    pub fn page(&self) -> usize {
        ((self.bounds.size.height / self.line_height) as usize).max(1)
    }
}
