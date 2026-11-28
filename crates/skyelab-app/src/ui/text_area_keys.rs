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
        let Some(lines) = area.lines.as_ref().filter(|l| l.text == self.buffer.text()) else {
            return;
        };
        let range = self.buffer.range();
        let (from, line_end) = match () {
            _ if select || range.is_empty() => (self.buffer.head(), area.line_end),
            _ if rows < 0 => (range.start, false),
            _ => (range.end, false),
        };
        let row = lines.row_of(from, line_end);
        let goal = area.goal_x.unwrap_or_else(|| lines.x_in(row, from));
        let last = lines.rows.len() - 1;
        let target = row.saturating_add_signed(rows).min(last);
        let (to, to_line_end) = if select && target == row {
            (
                if rows < 0 {
                    0
                } else {
                    self.buffer.text().len()
                },
                false,
            )
        } else {
            lines.offset_in_row(target, goal)
        };
        if select {
            self.buffer.select_to(to);
        } else {
            self.buffer.move_to(to);
        }
        self.moved(window, cx);
        if let Some(area) = self.area.as_mut() {
            area.goal_x = Some(goal);
            area.line_end = to_line_end;
        }
    }

    fn page(&self) -> isize {
        let lines = self.area.as_ref().and_then(|a| a.lines.as_ref());
        lines.map_or(1, |l| l.page() as isize)
    }

    fn jump_to_edge(
        &mut self,
        end: bool,
        select: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let to = if end { self.buffer.text().len() } else { 0 };
        if select {
            self.buffer.select_to(to);
        } else {
            self.buffer.move_to(to);
        }
        self.moved(window, cx);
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
        .on_action(
            cx.listener(|this, _: &MoveToStart, w, cx| this.jump_to_edge(false, false, w, cx)),
        )
        .on_action(cx.listener(|this, _: &MoveToEnd, w, cx| this.jump_to_edge(true, false, w, cx)))
        .on_action(
            cx.listener(|this, _: &SelectToStart, w, cx| this.jump_to_edge(false, true, w, cx)),
        )
        .on_action(cx.listener(|this, _: &SelectToEnd, w, cx| this.jump_to_edge(true, true, w, cx)))
}
