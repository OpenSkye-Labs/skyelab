//! A code editor's own keys, as gpui-component's code editor had them (its default language rules, the ones the
//! file preview's languages fell back to): Tab and Shift-Tab indent and outdent by two spaces at the caret, or whole
//! lines when text is selected; Cmd/Ctrl-] and -[ always whole lines; Enter keeps the line's indent, one level more
//! after an opening bracket, and puts an empty bracket pair on lines of their own.

use super::text_edit::Intent;
use super::text_input::{TextInput, TextInputEvent};
use gpui::{Context, Div, InteractiveElement as _, KeyBinding, Stateful, Window, actions};
use std::ops::Range;

actions!(
    code_editor,
    [Indent, Outdent, IndentLines, OutdentLines, NewLine]
);

/// A code editor's element context; `CONTEXT` is the predicate its own keys bind in.
pub(super) const KEY_CONTEXT: &str = "SkyeTextInput multi_line code";
const CONTEXT: &str = "SkyeTextInput && code";
const TAB: &str = "  ";

/// The keys on macOS (`mac`) or elsewhere; bound after the text area's, so they win in a code editor.
pub(crate) fn bindings(mac: bool) -> Vec<KeyBinding> {
    let (indent, outdent) = if mac {
        ("cmd-]", "cmd-[")
    } else {
        ("ctrl-]", "ctrl-[")
    };
    vec![
        KeyBinding::new("tab", Indent, Some(CONTEXT)),
        KeyBinding::new("shift-tab", Outdent, Some(CONTEXT)),
        KeyBinding::new(indent, IndentLines, Some(CONTEXT)),
        KeyBinding::new(outdent, OutdentLines, Some(CONTEXT)),
        KeyBinding::new("enter", NewLine, Some(CONTEXT)),
        KeyBinding::new("shift-enter", NewLine, Some(CONTEXT)),
    ]
}

impl TextInput {
    /// The bytes of the lines `range` touches: their starts.
    pub(super) fn line_starts(&self, range: Range<usize>) -> Vec<usize> {
        let text = self.buffer.text();
        let mut starts = vec![self.line_start(range.start)];
        starts.extend(
            text[range.start..range.end]
                .match_indices('\n')
                .map(|(i, _)| range.start + i + 1),
        );
        starts
    }

    /// Tab, Shift-Tab and the block keys: `lines` forces whole lines.
    fn indent(&mut self, out: bool, lines: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_editable() {
            return cx.propagate();
        }
        if self.buffer.has_extras() {
            return self.indent_all(out, lines, window, cx);
        }
        let range = self.buffer.range();
        let head = self.buffer.head();
        if !lines && range.is_empty() {
            if !out {
                return self.edit(head..head, TAB, Intent::Atomic, window, cx);
            }
            let start = self.line_start(head);
            if self.buffer.text()[start..].starts_with(TAB) {
                self.edit(start..start + TAB.len(), "", Intent::Atomic, window, cx);
                let at = head.saturating_sub(TAB.len()).max(start);
                self.buffer.select(at, at);
            }
            return self.moved(window, cx);
        }
        let starts = self.line_starts(range.clone());
        let (from, to) = (starts[0], self.line_end(range.end));
        let text = self.buffer.text();
        let mut new = String::with_capacity(to - from + starts.len() * TAB.len());
        // Each kept byte's new place: (old offset, shift so far) at each line start.
        let mut shifts: Vec<(usize, isize)> = Vec::new();
        let mut shift = 0isize;
        for (i, &s) in starts.iter().enumerate() {
            let end = starts.get(i + 1).copied().unwrap_or(to);
            let line = &text[s..end];
            shifts.push((s, shift));
            match out {
                false => {
                    new.push_str(TAB);
                    new.push_str(line);
                    shift += TAB.len() as isize;
                }
                true if line.starts_with(TAB) => {
                    new.push_str(&line[TAB.len()..]);
                    shift -= TAB.len() as isize;
                }
                true => new.push_str(line),
            }
        }
        let map = |o: usize| {
            let i = shifts.partition_point(|(s, _)| *s <= o).saturating_sub(1);
            let (s, before) = shifts[i];
            let removed = if out && text[s..].starts_with(TAB) {
                (o - s).min(TAB.len())
            } else {
                0
            };
            let added = if out { 0 } else { TAB.len() };
            (o as isize + before + added as isize - removed as isize).max(0) as usize
        };
        let (anchor, head) = (map(self.buffer.anchor()), map(self.buffer.head()));
        // Not through `edit`: an indent rewrites text that is there, so the insert cap must not cut it.
        let changed = self.buffer.replace(from..to, &new, Intent::Atomic);
        self.buffer.select(anchor, head);
        self.buffer.set_step_after(anchor, head);
        self.edited(changed, window, cx);
    }

    /// The row Enter reads at `at`, as gpui-base's `start_of_line_at` / `end_of_line_at`: the drawn row's ends, or the
    /// line's where the caret sits on one of them.
    fn enter_row(&self, at: usize) -> (usize, usize) {
        let (start, end) = (self.line_start(at), self.line_end(at));
        if self.code_hidden(at) {
            return (start, end);
        }
        match self.visual_row(at) {
            Some((s, e, _)) => (
                if s != at { s } else { start },
                if e != at { e } else { end },
            ),
            None => (start, end),
        }
    }

    fn leading_space(&self, from: usize) -> String {
        self.buffer.text()[from..]
            .chars()
            .take_while(|c| c.is_whitespace() && !matches!(c, '\n' | '\r'))
            .collect()
    }

    /// The indent a new line after `at` takes, as gpui-base's `indent_of_next_line_at`: what follows the end of the
    /// caret's row when deeper (only a soft-wrapped row's rest can be; at a line break it is empty), else this row's,
    /// a level more after an opener, a level less before a closer the language dedents.
    pub(super) fn next_indent(&self, at: usize) -> String {
        let rules = self.code_rules().expect("a code editor");
        let (start, end) = self.enter_row(at);
        let (mut indent, next) = (self.leading_space(start), self.leading_space(end));
        if next.len() > indent.len() {
            return next;
        }
        let text = self.buffer.text();
        if rules.opens_indent(&text[start..at]) {
            indent.push_str(TAB);
        } else if rules.closes_indent(&text[at..end]) {
            if indent.ends_with('\t') {
                indent.pop();
            } else {
                for _ in 0..TAB.len() {
                    if indent.ends_with(' ') {
                        indent.pop();
                    }
                }
            }
        }
        indent
    }

    fn new_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.buffer.marked().is_some() {
            return self.end_composition(window, cx);
        }
        if self.buffer.has_extras() {
            return self.enter_all(window, cx);
        }
        let range = self.buffer.range();
        let text = self.buffer.text();
        let at = range.start;
        let rules = self.code_rules().expect("a code editor");
        let pair = range.is_empty()
            && rules
                .brackets
                .iter()
                .any(|(o, c)| o != c && text[..at].ends_with(o) && text[at..].starts_with(c));
        if pair {
            let outer = self.leading_space(self.enter_row(at).0);
            let inner = format!("{outer}{TAB}");
            self.edit(
                range,
                &format!("\n{inner}\n{outer}"),
                Intent::Typing,
                window,
                cx,
            );
            let caret = at + 1 + inner.len();
            self.buffer.select(caret, caret);
            self.moved(window, cx);
        } else {
            let indent = self.next_indent(self.buffer.head());
            self.edit(range, &format!("\n{indent}"), Intent::Typing, window, cx);
        }
        // A line break closes the typing run it ends.
        self.buffer.end_step();
        cx.emit(TextInputEvent::PressEnter {
            secondary: false,
            shift: false,
        });
    }
}

impl TextInput {
    /// The caret's row in the last frame of a code editor: its start, its end, and whether a soft wrap follows it.
    fn visual_row(&self, at: usize) -> Option<(usize, usize, bool)> {
        let area = self.area.as_ref().filter(|_| self.is_code())?;
        let lines = area
            .lines
            .as_ref()
            .filter(|l| l.version == self.buffer.version())?;
        if !lines.holds(at) {
            return self.map_row(at, area.line_end);
        }
        let r = lines.row_of(at, area.line_end);
        let row = lines.row(r).range.clone();
        let wrapped = r < lines.last_built() && lines.row(r + 1).range.start == row.end;
        Some((row.start, row.end, wrapped))
    }

    /// The row holding `at` from the whole line map, for a caret off the built rows (as gpui-base's
    /// `start_of_line_at` reads its whole wrap map): the earlier row at a soft wrap when `line_end`.
    fn map_row(&self, at: usize, line_end: bool) -> Option<(usize, usize, bool)> {
        let map = &self.code.as_ref()?.map;
        if !map.is_current(&self.buffer) {
            return None;
        }
        let row = |r: usize| {
            let (line, k) = map.line_of_row(r);
            let start = map.line_start(line);
            let local = map.wrap(line).row(k);
            (
                start + local.start..start + local.end,
                k + 1 < map.wrap(line).count(),
            )
        };
        let mut r = map.row_of(at);
        if line_end && r > 0 && row(r).0.start == at && map.line_of_row(r).1 > 0 {
            r -= 1;
        }
        let (range, wrapped) = row(r);
        Some((range.start, range.end, wrapped))
    }

    /// Home: a code editor's first press goes to the row's start, the next to the line's.
    pub(super) fn home_target(&self, at: usize) -> usize {
        match self.visual_row(at) {
            Some((start, _, _)) if start != at => start,
            _ => self.line_start(at),
        }
    }

    /// End: a code editor's first press goes to the row's end (the caret staying on that row), the next to the
    /// line's.
    pub(super) fn go_end(&mut self, select: bool, window: &mut Window, cx: &mut Context<Self>) {
        let at = self.buffer.head();
        let (to, row_end) = match self.visual_row(at) {
            Some((_, end, wrapped)) if end != at => (end, wrapped),
            _ => (self.line_end(at), false),
        };
        self.go(to, select, window, cx);
        self.keep_line_end(row_end);
    }
}

pub(super) fn on_actions(el: Stateful<Div>, cx: &mut Context<TextInput>) -> Stateful<Div> {
    el.on_action(cx.listener(|this, _: &Indent, w, cx| this.indent(false, false, w, cx)))
        .on_action(cx.listener(|this, _: &Outdent, w, cx| this.indent(true, false, w, cx)))
        .on_action(cx.listener(|this, _: &IndentLines, w, cx| this.indent(false, true, w, cx)))
        .on_action(cx.listener(|this, _: &OutdentLines, w, cx| this.indent(true, true, w, cx)))
        .on_action(
            cx.listener(|this, _: &NewLine, w, cx| match this.is_editable() {
                true => this.new_line(w, cx),
                // Read-only, Enter is the view's around it, as gpui-component's code editor left it.
                false => cx.propagate(),
            }),
        )
}
