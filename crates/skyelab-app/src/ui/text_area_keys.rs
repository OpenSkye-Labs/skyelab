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
    fn vertical(&mut self, rows: isize, select: bool, window: &mut Window, cx: &mut Context<Self>) {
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
        let (from, line_end) = match () {
            _ if select || range.is_empty() => (self.buffer.head(), area.line_end),
            _ if rows < 0 => (range.start, false),
            _ => (range.end, false),
        };
        // A caret scrolled out of a code editor's built rows is placed by its whole line map.
        let unbuilt = self.code_row(from).filter(|_| !lines.holds(from));
        let row = unbuilt.unwrap_or_else(|| lines.row_of(from, line_end));
        // A code editor takes the column from the offset's own row, not the one a soft wrap's end keeps it on, as
        // gpui-component's code editor did: after End, Down goes to the next row's start.
        let column_row = if self.is_code() {
            lines.row_of(from, false)
        } else {
            row
        };
        let goal = area.goal_x.unwrap_or_else(|| lines.x_in(column_row, from));
        let column = area
            .goal_column
            .unwrap_or_else(|| from - self.line_start(from));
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
    el.on_action(cx.listener(|this, _: &Up, w, cx| this.vertical(-1, false, w, cx)))
        .on_action(cx.listener(|this, _: &Down, w, cx| this.vertical(1, false, w, cx)))
        .on_action(cx.listener(|this, _: &SelectUp, w, cx| this.vertical(-1, true, w, cx)))
        .on_action(cx.listener(|this, _: &SelectDown, w, cx| this.vertical(1, true, w, cx)))
        .on_action(cx.listener(|this, _: &PageUp, w, cx| {
            let page = this.page();
            this.vertical(-page, false, w, cx)
        }))
        .on_action(cx.listener(|this, _: &PageDown, w, cx| {
            let page = this.page();
            this.vertical(page, false, w, cx)
        }))
        .on_action(cx.listener(|this, _: &MoveToStart, w, cx| this.go(0, false, w, cx)))
        .on_action(cx.listener(|this, _: &MoveToEnd, w, cx| this.go(this.text_end(), false, w, cx)))
        .on_action(cx.listener(|this, _: &SelectToStart, w, cx| this.go(0, true, w, cx)))
        .on_action(
            cx.listener(|this, _: &SelectToEnd, w, cx| this.go(this.text_end(), true, w, cx)),
        )
}
