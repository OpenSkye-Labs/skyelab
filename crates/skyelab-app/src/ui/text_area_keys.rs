//! A text area's own keys, bound only where the input is multi-line: rows up and down keeping their column, pages,
//! and the whole text's start and end. Home and End there mean the paragraph's (`line_start`, `line_end`).

use super::text_input::TextInput;
use super::text_input_keys::AREA_CONTEXT;
use gpui::{Context, Div, InteractiveElement as _, KeyBinding, Stateful, Window, actions};

actions!(
    text_area,
    [
        Up,
        Down,
        SelectUp,
        SelectDown,
        PageUp,
        PageDown,
        MoveToStart,
        MoveToEnd,
        SelectToStart,
        SelectToEnd,
    ]
);

/// The keys on macOS (`mac`) or elsewhere; bound after the one-line keys, so they win in a text area.
pub(crate) fn bindings(mac: bool) -> Vec<KeyBinding> {
    macro_rules! keys {
        ($($key:literal => $action:expr),* $(,)?) => {
            vec![$(KeyBinding::new($key, $action, Some(AREA_CONTEXT))),*]
        };
    }
    let mut keys = keys![
        "up" => Up,
        "down" => Down,
        "shift-up" => SelectUp,
        "shift-down" => SelectDown,
        "pageup" => PageUp,
        "pagedown" => PageDown,
    ];
    keys.extend(if mac {
        keys![
            "cmd-up" => MoveToStart,
            "cmd-down" => MoveToEnd,
            "cmd-shift-up" => SelectToStart,
            "cmd-shift-down" => SelectToEnd,
        ]
    } else {
        keys![
            "ctrl-home" => MoveToStart,
            "ctrl-end" => MoveToEnd,
            "ctrl-shift-home" => SelectToStart,
            "ctrl-shift-end" => SelectToEnd,
        ]
    });
    keys
}

impl TextInput {
    /// Where the paragraph holding `at` starts: the text's start on one line.
    pub(super) fn line_start(&self, at: usize) -> usize {
        match self.area {
            Some(_) => self.buffer.text()[..at].rfind('\n').map_or(0, |n| n + 1),
            None => 0,
        }
    }

    pub(super) fn line_end(&self, at: usize) -> usize {
        let text = self.buffer.text();
        match self.area {
            Some(_) => text[at..].find('\n').map_or(text.len(), |n| at + n),
            None => text.len(),
        }
    }

    /// Moves `rows` rows (negative: up) from the caret's row, keeping the column the last vertical move had.
    pub(super) fn vertical(
        &mut self,
        rows: isize,
        select: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.vertical_by(rows, select, false, window, cx);
    }

    /// `page`: a page key, which in a code editor moves a selection from its head (gpui-base passes
    /// `collapse: false` for pages, `input/base/movement.rs:396`).
    fn vertical_by(
        &mut self,
        rows: isize,
        select: bool,
        page: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(area) = self.area.as_ref() else {
            return;
        };
        let Some(lines) = area
            .lines
            .as_ref()
            .filter(|l| l.version == self.buffer.version())
        else {
            return;
        };
        let range = self.buffer.range();
        let code = self.is_code();
        // `fresh`: the column comes from `from` itself, not the last vertical move.
        let (from, line_end, fresh) = match () {
            _ if select || range.is_empty() || (code && page) => {
                (self.buffer.head(), area.line_end, false)
            }
            // gpui-base starts Up from a selection at `previous_boundary(start - 1)` (`movement.rs:270`).
            _ if code && rows < 0 => {
                let before = range.start.saturating_sub(1);
                let at = self.buffer.snap(before);
                let from = if at == before {
                    self.buffer.prev_grapheme(at)
                } else {
                    at
                };
                (from, false, true)
            }
            // From the end, the caret's line-end affinity comes along when the end is the head.
            _ if code => {
                let line_end = area.line_end && range.end == self.buffer.head();
                (range.end, line_end, true)
            }
            _ if rows < 0 => (range.start, false, false),
            _ => (range.end, false, false),
        };
        // A caret scrolled out of a code editor's built rows is placed by its whole line map.
        let unbuilt = self.code_row(from).filter(|_| !lines.holds(from));
        let row = unbuilt.unwrap_or_else(|| lines.row_of(from, line_end));
        // A code editor takes the column from the offset's own row, not the one a soft wrap's end keeps it on, as
        // gpui-component's code editor did: after End, Down goes to the next row's start.
        let column_row = if self.is_code() && !fresh {
            lines.row_of(from, false)
        } else {
            row
        };
        let goal = (area.goal_x.filter(|_| !fresh)).unwrap_or_else(|| lines.x_in(column_row, from));
        let column =
            (area.goal_column.filter(|_| !fresh)).unwrap_or_else(|| from - self.line_start(from));
        let last = lines.total - 1;
        let target = row.saturating_add_signed(rows).min(last);
        let off_view = match unbuilt {
            Some(_) => self.code_row_line_start(target),
            None => self.code_row_off_view(target),
        };
        let (to, to_line_end) = if select && target == row {
            (
                if rows < 0 {
                    0
                } else {
                    self.buffer.text().len()
                },
                false,
            )
        } else if let Some(line_start) = off_view {
            // Off the view, gpui-component's code editor kept the column in the line, not the x.
            let len = super::code_layout::line_at(self.buffer.text(), line_start).len();
            (line_start + column.min(len), false)
        } else {
            lines.offset_in_row(target, goal)
        };
        self.go(to, select, window, cx);
        if let Some(area) = self.area.as_mut() {
            area.goal_column = Some(column);
            // An x read from a row that wasn't built means nothing: the column carries the move.
            area.goal_x = unbuilt.is_none().then_some(goal);
            area.line_end = to_line_end;
        }
    }

    fn page(&self) -> isize {
        let lines = self.area.as_ref().and_then(|a| a.lines.as_ref());
        lines.map_or(1, |l| l.page() as isize)
    }

    fn text_end(&self) -> usize {
        self.buffer.text().len()
    }
}

pub(super) fn on_actions(el: Stateful<Div>, cx: &mut Context<TextInput>) -> Stateful<Div> {
    el.on_action(cx.listener(|this, _: &Up, w, cx| {
        this.over_all(w, cx, |t, w, cx| t.vertical(-1, false, w, cx))
    }))
    .on_action(cx.listener(|this, _: &Down, w, cx| {
        this.over_all(w, cx, |t, w, cx| t.vertical(1, false, w, cx))
    }))
    .on_action(cx.listener(|this, _: &SelectUp, w, cx| {
        this.over_all(w, cx, |t, w, cx| t.vertical(-1, true, w, cx))
    }))
    .on_action(cx.listener(|this, _: &SelectDown, w, cx| {
        this.over_all(w, cx, |t, w, cx| t.vertical(1, true, w, cx))
    }))
    .on_action(cx.listener(|this, _: &PageUp, w, cx| {
        let page = this.page();
        this.over_all(w, cx, |t, w, cx| t.vertical_by(-page, false, true, w, cx))
    }))
    .on_action(cx.listener(|this, _: &PageDown, w, cx| {
        let page = this.page();
        this.over_all(w, cx, |t, w, cx| t.vertical_by(page, false, true, w, cx))
    }))
    .on_action(cx.listener(|this, _: &MoveToStart, w, cx| this.go(0, false, w, cx)))
    .on_action(cx.listener(|this, _: &MoveToEnd, w, cx| this.go(this.text_end(), false, w, cx)))
    .on_action(cx.listener(|this, _: &SelectToStart, w, cx| {
        this.over_all(w, cx, |t, w, cx| t.go(0, true, w, cx))
    }))
    .on_action(cx.listener(|this, _: &SelectToEnd, w, cx| {
        this.over_all(w, cx, |t, w, cx| t.go(t.text_end(), true, w, cx))
    }))
}
