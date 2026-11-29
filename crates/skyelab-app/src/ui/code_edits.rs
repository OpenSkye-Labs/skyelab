//! A code editor's edits with several cursors, as gpui-component's code editor makes them (gpui-base 0.11
//! `input/base/state.rs` `replace_text_in_ranges`, `delete_selections`, `paste`, `cut`, `editor/indent.rs`): each runs
//! at every selection as one undo step. Pairs and the bracket split stay single-cursor, as theirs.

use super::text_cursors::{Sel, merge};
use super::text_edit::{Intent, MAX_CODE_INSERT, clip_to};
use super::text_input::{TextInput, TextInputEvent};
use gpui::{ClipboardItem, Context, Window};
use std::ops::Range;

const TAB: &str = "  ";

/// What each of `n` cursors may insert: an equal share of the one edit's cap.
pub(super) fn share(text: &str, n: usize) -> &str {
    clip_to(text, MAX_CODE_INSERT / n.max(1))
}

impl TextInput {
    /// Joins the selections that meet, as theirs does before typing over them.
    fn merged(&mut self) -> Vec<(usize, usize)> {
        self.buffer.set_selections(&self.buffer.selections(), false);
        self.buffer.selections()
    }

    /// `edits` (one per selection, the primary's first) as one step; undo puts back `before`.
    fn edit_all(
        &mut self,
        edits: Vec<(Range<usize>, String)>,
        before: Vec<(usize, usize)>,
        after: Option<Vec<(usize, usize)>>,
        intent: Intent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let n = edits.len();
        let edits: Vec<_> = (edits.into_iter())
            .map(|(r, new)| (r, share(&new, n).to_owned()))
            .collect();
        let changed = self.buffer.replace_ranges(&edits, before, after, intent);
        self.edited(changed, window, cx);
    }

    /// `text` over every selection.
    fn replace_all(
        &mut self,
        text: &str,
        intent: Intent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let before = self.merged();
        let edits = (self.buffer.ranges().into_iter())
            .map(|r| (r, text.to_owned()))
            .collect();
        self.edit_all(edits, before, None, intent, window, cx);
    }

    /// Typed text at every cursor: a typing run when it is one line at carets only (gpui-base `typing_intent`).
    pub(super) fn type_all(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_editable() {
            return;
        }
        let typing = !text.is_empty()
            && !text.contains(['\n', '\r'])
            && self.buffer.ranges().iter().all(|r| r.is_empty());
        let intent = if typing {
            Intent::Typing
        } else {
            Intent::Atomic
        };
        self.replace_all(text, intent, window, cx);
    }

    /// A delete key at every cursor: a selection goes, a caret takes `reach` from its head; deletes that meet join.
    pub(super) fn delete_all(
        &mut self,
        intent: Intent,
        reach: impl Fn(&Self, usize) -> Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let before = self.buffer.selections();
        let carets = self.buffer.ranges().iter().all(|r| r.is_empty());
        let mut sels: Vec<Sel> = (self.buffer.ranges().into_iter())
            .zip(&before)
            .map(|(r, &(_, head))| {
                let r = if r.is_empty() { reach(self, head) } else { r };
                Sel {
                    anchor: r.start,
                    head: r.end,
                    ..Sel::default()
                }
            })
            .collect();
        merge(&mut sels);
        let edits = sels.iter().map(|s| (s.range(), String::new())).collect();
        let intent = if carets { intent } else { Intent::Atomic };
        self.edit_all(edits, before, None, intent, window, cx);
    }

    /// Enter at every cursor: a line break and the indent a new line after that cursor takes; no bracket split.
    pub(super) fn enter_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let before = self.merged();
        let edits = (before.iter())
            .map(|&(a, h)| (a.min(h)..a.max(h), format!("\n{}", self.next_indent(h))))
            .collect();
        self.edit_all(edits, before, None, Intent::Atomic, window, cx);
        self.buffer.end_step();
        cx.emit(TextInputEvent::PressEnter {
            secondary: false,
            shift: false,
        });
    }

    /// Cut: every selected text in text order, joined by line breaks, then each deleted; carets only cut nothing.
    pub(super) fn cut_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut ranges = self.buffer.ranges();
        if ranges.iter().all(|r| r.is_empty()) {
            return;
        }
        ranges.sort_by_key(|r| r.start);
        let text = self.buffer.text();
        let texts: Vec<&str> = (ranges.into_iter().filter(|r| !r.is_empty()))
            .map(|r| &text[r])
            .collect();
        cx.write_to_clipboard(ClipboardItem::new_string(texts.join("\n")));
        self.replace_all("", Intent::Atomic, window, cx);
    }

    /// Paste: one clipboard line per selection in text order when there are as many lines, else all of it at each.
    pub(super) fn paste_all(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let before = self.merged();
        let lines: Vec<&str> = text.split('\n').collect();
        if before.len() > 1 && lines.len() == before.len() {
            let mut ranges = self.buffer.ranges();
            let primary = ranges[0].clone();
            ranges.sort_by_key(|r| r.start);
            let mut edits: Vec<(Range<usize>, String)> = (ranges.into_iter())
                .zip(lines)
                .map(|(r, line)| (r, line.to_owned()))
                .collect();
            let p = (edits.iter().position(|(r, _)| *r == primary))
                .expect("the primary is a selection");
            edits.swap(0, p);
            self.edit_all(edits, before, None, Intent::Atomic, window, cx);
        } else {
            self.replace_all(text, Intent::Atomic, window, cx);
        }
    }

    /// Tab, Shift-Tab and the block keys at every cursor, as gpui-base's `apply_indent`: whole lines (every
    /// selection's, each once) when `lines` or any selection is not empty, else at each caret; the selections are
    /// mapped through the edits, their columns reset, and not joined.
    pub(super) fn indent_all(
        &mut self,
        out: bool,
        lines: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let before = self.buffer.selections();
        let block = lines || self.buffer.ranges().iter().any(|r| !r.is_empty());
        let text = self.buffer.text();
        let tab_at = |s: usize| text[s..].starts_with(TAB);
        let mut ranges: Vec<Range<usize>> = Vec::new();
        if block {
            let mut starts: Vec<usize> = (self.buffer.ranges().iter())
                .flat_map(|r| self.line_starts(r.clone()))
                .collect();
            starts.sort_unstable();
            starts.dedup();
            ranges.extend((starts.into_iter()).filter_map(|s| match out {
                false => Some(s..s),
                true => tab_at(s).then(|| s..s + TAB.len()),
            }));
        } else {
            for &(_, h) in &before {
                let s = self.line_start(h);
                match out {
                    false => ranges.push(h..h),
                    true if tab_at(s) => ranges.push(s..s + TAB.len()),
                    true => {}
                }
            }
            ranges.sort_by_key(|r| r.start);
            let mut last_end = None;
            ranges.retain(|r| {
                let keep = last_end.is_none_or(|e| r.start >= e);
                if keep {
                    last_end = Some(r.end);
                }
                keep
            });
        }
        if ranges.is_empty() {
            return;
        }
        let len = TAB.len();
        let map = |o: usize| match out {
            false => o + ranges.partition_point(|r| r.start <= o) * len,
            true => {
                let whole = ranges.partition_point(|r| r.end <= o);
                let partial = ranges.get(whole).map_or(0, |r| o.saturating_sub(r.start));
                o - whole * len - partial
            }
        };
        let after: Vec<(usize, usize)> = before.iter().map(|&(a, h)| (map(a), map(h))).collect();
        let new = if out { "" } else { TAB };
        let edits: Vec<_> = ranges.into_iter().map(|r| (r, new.to_owned())).collect();
        // Not through `edit_all`: an indent rewrites text that is there, so the insert cap must not cut it.
        let changed = (self.buffer).replace_ranges(&edits, before, Some(after), Intent::Atomic);
        self.edited(changed, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_CODE_INSERT, share};

    #[test]
    fn each_cursor_inserts_its_share_of_the_cap() {
        let big = "é".repeat(MAX_CODE_INSERT);
        for n in [1, 2, 3, 300] {
            let one = share(&big, n);
            assert!(one.len() * n <= MAX_CODE_INSERT, "{n} cursors");
            assert!(
                one.len() + 2 > MAX_CODE_INSERT / n,
                "{n} cursors get their whole share"
            );
        }
        assert_eq!(share("short", 300), "short");
    }
}
