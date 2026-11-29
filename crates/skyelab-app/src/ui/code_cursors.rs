//! A code editor's extra cursors, as gpui-component's code editor has them: the add-cursor keys (one display row up
//! or down from every selection's head), every move and select run once per selection with that selection's own
//! column, Escape back to the primary, and Copy of every selection.

use super::text_cursors::{Sel, merge};
use super::text_input::TextInput;
use gpui::{
    ClipboardItem, Context, Div, InteractiveElement as _, KeyBinding, MouseButton, MouseDownEvent,
    Pixels, Point, Stateful, Window, actions, px,
};

actions!(code_editor, [AddCursorAbove, AddCursorBelow]);

const CONTEXT: &str = "SkyeTextInput && code";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Os {
    Mac,
    Windows,
    Linux,
}

impl Os {
    pub(crate) fn this() -> Self {
        if cfg!(target_os = "macos") {
            Os::Mac
        } else if cfg!(target_os = "windows") {
            Os::Windows
        } else {
            Os::Linux
        }
    }
}

/// The add-cursor keys on `os`, as gpui-base binds them (`input/base/state.rs:242-252`).
pub(crate) fn bindings(os: Os) -> Vec<KeyBinding> {
    let m = match os {
        Os::Mac => "cmd-alt",
        Os::Windows => "ctrl-alt",
        Os::Linux => "shift-alt",
    };
    let (up, down) = (format!("{m}-up"), format!("{m}-down"));
    // A binding keeps its keystroke text for the app's life; there are two per OS.
    let (up, down): (&'static str, &'static str) = (up.leak(), down.leak());
    vec![
        KeyBinding::new(up, AddCursorAbove, Some(CONTEXT)),
        KeyBinding::new(down, AddCursorBelow, Some(CONTEXT)),
    ]
}

impl TextInput {
    /// Every selection as (anchor, head), the primary first.
    #[cfg(test)]
    pub(super) fn selections(&self) -> Vec<(usize, usize)> {
        self.buffer.selections()
    }

    /// Each selection's painted fill box in the last frame.
    #[cfg(test)]
    pub(super) fn painted_selection_fills(&self) -> Vec<gpui::Bounds<gpui::Pixels>> {
        self.code
            .as_ref()
            .map(|c| c.fills.clone())
            .unwrap_or_default()
    }

    fn primary_sel(&self) -> Sel {
        let area = self.area.as_ref();
        Sel {
            anchor: self.buffer.anchor(),
            head: self.buffer.head(),
            goal_x: area.and_then(|a| a.goal_x).map(f32::from),
            goal_column: area.and_then(|a| a.goal_column),
        }
    }

    fn put_primary(&mut self, s: Sel, line_end: bool) {
        self.buffer.set_primary(s.anchor, s.head);
        if let Some(area) = self.area.as_mut() {
            area.goal_x = s.goal_x.map(px);
            area.goal_column = s.goal_column;
            area.line_end = line_end;
        }
    }

    fn line_end_flag(&self) -> bool {
        self.area.as_ref().is_some_and(|a| a.line_end)
    }

    /// Runs `step` (a move or select written for the primary) once per selection, each standing in as the primary
    /// with its own column (line-end affinity is the primary's alone), then merges them. With no extras, just
    /// `step`, so a single caret behaves exactly as before.
    pub(super) fn over_all(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        step: impl Fn(&mut Self, &mut Window, &mut Context<Self>),
    ) {
        if !self.buffer.has_extras() {
            return step(self, window, cx);
        }
        let line_end = self.line_end_flag();
        let mut all = vec![self.primary_sel()];
        all.extend(self.buffer.take_extras());
        let mut primary_line_end = false;
        for (i, s) in all.iter_mut().enumerate() {
            self.put_primary(*s, i == 0 && line_end);
            step(self, window, cx);
            *s = self.primary_sel();
            if i == 0 {
                primary_line_end = self.line_end_flag();
            }
        }
        // A step at the text's ends passes its key on with one caret only, as gpui-base's.
        cx.stop_propagation();
        merge(&mut all);
        let primary = all.remove(0);
        self.put_primary(primary, primary_line_end);
        self.buffer.set_extras(all);
        self.revealed = None;
        cx.notify();
    }

    /// A caret one display row up (`rows < 0`) or down from each selection's head, as gpui-base's
    /// `add_cursor_vertical`: in list order, keeping that selection's column, none where it would not move or onto a
    /// caret already there; not merged; the newest scrolled into view.
    fn add_cursor(&mut self, rows: isize, window: &mut Window, cx: &mut Context<Self>) {
        let line_end = self.line_end_flag();
        let mut all = vec![self.primary_sel()];
        all.extend(self.buffer.take_extras());
        let mut taken: Vec<usize> = all.iter().map(|s| s.head).collect();
        let mut added = Vec::new();
        for (i, s) in all.iter().enumerate() {
            let from = Sel {
                anchor: s.head,
                ..*s
            };
            self.put_primary(from, i == 0 && line_end);
            self.vertical(rows, false, window, cx);
            let to = self.primary_sel();
            if to.head == s.head || taken.contains(&to.head) {
                continue;
            }
            taken.push(to.head);
            added.push(Sel::caret(to.head).with_goal(to));
        }
        cx.stop_propagation();
        let newest = added.last().map(|s| s.head);
        let primary = all.remove(0);
        self.put_primary(primary, line_end);
        all.extend(added);
        self.buffer.set_extras(all);
        if let (Some(at), Some(code)) = (newest, self.code.as_mut()) {
            code.reveal = Some(at);
        }
        self.revealed = Some((self.buffer.anchor(), self.buffer.head()));
        self.pause_blink(cx);
        cx.notify();
    }

    /// Escape with extra cursors: back to the primary, the key kept. False when there were none.
    pub(super) fn drop_extras(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.buffer.has_extras() {
            return false;
        }
        self.buffer.set_extras(Vec::new());
        self.buffer.end_step();
        cx.notify();
        true
    }

    /// What Copy puts on the clipboard with extras: every selected text in text order, joined by line breaks
    /// (gpui-base `state.rs:3337`); `None` when nothing is selected (or there are no extras: the caller copies).
    pub(super) fn copied_from_all(&self) -> Option<Option<String>> {
        if !self.buffer.has_extras() {
            return None;
        }
        let mut ranges: Vec<_> = self
            .buffer
            .selections()
            .into_iter()
            .map(|(a, h)| a.min(h)..a.max(h))
            .filter(|r| !r.is_empty())
            .collect();
        ranges.sort_by_key(|r| r.start);
        let text = self.buffer.text();
        let texts: Vec<&str> = ranges.into_iter().map(|r| &text[r]).collect();
        Some((!texts.is_empty()).then(|| texts.join("\n")))
    }

    /// Copy with extras: every selection; nothing selected leaves the key to the window.
    pub(super) fn copy_all(&mut self, cx: &mut Context<Self>) {
        match self.copied_from_all().flatten() {
            Some(text) => cx.write_to_clipboard(ClipboardItem::new_string(text)),
            None => cx.propagate(),
        }
    }
}

impl Sel {
    fn with_goal(mut self, from: Sel) -> Self {
        (self.goal_x, self.goal_column) = (from.goal_x, from.goal_column);
        self
    }
}

pub(super) fn on_actions(el: Stateful<Div>, cx: &mut Context<TextInput>) -> Stateful<Div> {
    el.on_action(cx.listener(|this, _: &AddCursorAbove, w, cx| this.add_cursor(-1, w, cx)))
        .on_action(cx.listener(|this, _: &AddCursorBelow, w, cx| this.add_cursor(1, w, cx)))
}

impl TextInput {
    /// A press in a code editor with Alt held, as gpui-base's (`input/base/state.rs:2934-2952`): Alt adds a caret
    /// unless the point is inside a selection or on a caret; Alt-Shift (on Linux also Ctrl-Alt) collapses to a caret
    /// there. Either way a drag on from it makes a column block. False when the press is not one of these.
    pub(super) fn cursor_press(
        &mut self,
        event: &MouseDownEvent,
        at: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(code) = self.code.as_mut() else {
            return false;
        };
        code.column = None;
        let m = event.modifiers;
        if event.button != MouseButton::Left || event.click_count >= 2 || !m.alt {
            return false;
        }
        let past = self.columns_past(event.position);
        if let Some(code) = self.code.as_mut() {
            code.column = Some((at, past));
        }
        if m.shift || (cfg!(target_os = "linux") && m.control) {
            self.buffer.move_to(at);
            self.moved(window, cx);
            return true;
        }
        let taken = self.buffer.selections().into_iter().any(|(a, h)| {
            let r = a.min(h)..a.max(h);
            r.contains(&at) || (r.is_empty() && r.start == at)
        });
        if !taken {
            let mut extras = self.buffer.take_extras();
            extras.push(Sel::caret(at));
            self.buffer.set_extras(extras);
            self.buffer.end_step();
        }
        self.pause_blink(cx);
        cx.notify();
        true
    }

    /// How many space widths past the end of its line the point lies (0 inside it, or on a soft-wrapped row that
    /// isn't the line's last), as gpui-base's `columns_past_line_end`.
    fn columns_past(&self, p: Point<Pixels>) -> usize {
        let (Some(area), Some(code)) = (self.area.as_ref(), self.code.as_ref()) else {
            return 0;
        };
        let Some(lines) = area
            .lines
            .as_ref()
            .filter(|l| l.version == self.buffer.version())
        else {
            return 0;
        };
        let space = code.ascii.as_ref().map_or(px(0.), |a| a.space());
        let (offset, line_end) = lines.offset_at(p);
        let row = lines.row(lines.row_of(offset, line_end)).range.clone();
        let end = self.line_end(row.start);
        let end = end - usize::from(self.buffer.text()[..end].ends_with('\r'));
        if space <= px(0.) || row.end != end {
            return 0;
        }
        let past = p.x - lines.place(row.end, true).x;
        if past <= px(0.) {
            0
        } else {
            (past / space).round() as usize
        }
    }

    /// A drag on from an Alt press: one selection per display row between the press and `to`, over the same byte
    /// columns (those past a short row's end kept), each clipped to its row, the top one the primary; not merged.
    pub(super) fn column_drag(&mut self, to: Point<Pixels>, at: usize) -> bool {
        let Some(start) = self.code.as_ref().and_then(|c| c.column) else {
            return false;
        };
        let past = self.columns_past(to);
        let code = self.code.as_ref().expect("checked above");
        let map = &code.map;
        let row_range = |r: usize| {
            let (line, k) = map.line_of_row(r);
            let local = map.wrap(line).row(k);
            let ls = map.line_start(line);
            ls + local.start..ls + local.end
        };
        let point = |(offset, past): (usize, usize)| {
            let r = map.row_of(offset);
            (r, offset.saturating_sub(row_range(r).start) + past)
        };
        let ((r0, c0), (r1, c1)) = (point(start), point((at, past)));
        let text = self.buffer.text();
        let place = |row: &std::ops::Range<usize>, c: usize| {
            text.floor_char_boundary((row.start + c).min(row.end))
        };
        let mut sels: Vec<Sel> = (r0.min(r1)..=r0.max(r1))
            .map(|r| {
                let row = row_range(r);
                Sel {
                    anchor: place(&row, c0.min(c1)),
                    head: place(&row, c0.max(c1)),
                    ..Sel::default()
                }
            })
            .collect();
        let primary = sels.remove(0);
        self.buffer.select(primary.anchor, primary.head);
        self.buffer.set_extras(sels);
        true
    }
}

impl TextInput {
    /// The pointer over the input: a crosshair while Alt is held over a code editor, as gpui-base's multi-line
    /// inputs (`input/base/state.rs:5613`), else the text beam.
    pub(super) fn pointer(&self, window: &Window) -> gpui::CursorStyle {
        match self.is_code() && window.modifiers().alt {
            true => gpui::CursorStyle::Crosshair,
            false => gpui::CursorStyle::IBeam,
        }
    }

    /// The pointer the last frame chose.
    #[cfg(test)]
    pub(super) fn pointer_style(&self) -> gpui::CursorStyle {
        self.code
            .as_ref()
            .map_or(gpui::CursorStyle::IBeam, |c| c.pointer)
    }
}
