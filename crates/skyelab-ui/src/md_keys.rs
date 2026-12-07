//! A Markdown text area's keys (T3's composer shortcuts, #330), only where `markdown` is on: Shift-Enter continues a
//! list, task or quote item (and on an empty one removes its marker); Tab and Shift-Tab indent and outdent its
//! lines; in a code block Enter keeps the line's indent, and a closing fence or a third Enter after two blank lines
//! leaves the block. The text stays the Markdown typed, so the triggers (`- `, `1. `, `> `, `# `, `---`) need
//! nothing but the styling. Everything else falls through to the text area's own keys.

use super::md_live::{is_fence, task_box};
use super::text_edit::Intent;
use super::text_input::{TextInput, TextInputEvent};
use gpui::{Context, Div, InteractiveElement as _, KeyBinding, Stateful, Window, actions};

actions!(markdown, [Indent, Outdent]);

/// A Markdown text area's element context, and the predicate its keys bind in.
pub(super) const KEY_CONTEXT: &str = "SkyeTextInput multi_line markdown";
const CONTEXT: &str = "SkyeTextInput && markdown";

/// Bound after the text area's keys.
pub fn bindings() -> Vec<KeyBinding> {
    vec![
        KeyBinding::new("tab", Indent, Some(CONTEXT)),
        KeyBinding::new("shift-tab", Outdent, Some(CONTEXT)),
    ]
}

/// A list, task or quote marker at the start of `t` (a line without its indent): its length with the space.
pub(super) fn item_marker(t: &str) -> Option<usize> {
    let digits = t.bytes().take_while(u8::is_ascii_digit).count();
    let n = match t.as_bytes().first()? {
        b'-' | b'*' | b'+' | b'>' => 1,
        _ if (1..=9).contains(&digits) && matches!(t.as_bytes().get(digits), Some(b'.' | b')')) => {
            digits + 1
        }
        _ => return None,
    };
    t[n..].starts_with(' ').then_some(n + 1)
}

/// What Shift-Enter on `line` does.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Continue {
    /// A new item: this at the next line's start.
    Item(String),
    /// The item is empty: the line is cleared and the list ends.
    Exit,
}

/// Where an item line's text starts (after its indent, marker and task box), and whether it has a task box.
pub(super) fn item_body(line: &str) -> Option<(usize, bool)> {
    let trimmed = line.trim_start();
    let n = item_marker(trimmed)?;
    let task = !trimmed.starts_with('>') && task_box(&trimmed[n..]).is_some();
    Some((
        line.len() - trimmed.len() + n + if task { 4 } else { 0 },
        task,
    ))
}

pub(super) fn continue_item(line: &str) -> Option<Continue> {
    let trimmed = line.trim_start();
    let lead = &line[..line.len() - trimmed.len()];
    let n = item_marker(trimmed)?;
    let marker = &trimmed[..n];
    let (at, task) = item_body(line)?;
    let body = &line[at..];
    if body.trim().is_empty() {
        return Some(Continue::Exit);
    }
    let next = match marker[..n - 2].parse::<u32>() {
        Ok(number) => format!("{}{} ", number.saturating_add(1), &marker[n - 2..n - 1]),
        Err(_) => marker.to_owned(),
    };
    Some(Continue::Item(format!(
        "{lead}{next}{}",
        if task { "[ ] " } else { "" }
    )))
}

impl TextInput {
    /// Whether the line starting at `line_start` is inside a code block: an odd count of fences above it.
    fn in_code_block(&self, line_start: usize) -> bool {
        let above = &self.buffer.text()[..line_start];
        above.split('\n').filter(|l| is_fence(l)).count() % 2 == 1
    }

    /// Enter or Shift-Enter in a Markdown text area: `true` when a Markdown rule took it (a line was added).
    pub(super) fn md_enter(
        &mut self,
        shift: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.is_markdown() || !self.is_editable() || self.buffer.has_extras() {
            return false;
        }
        let range = self.buffer.range();
        let start = self.line_start(range.start);
        let end = self.line_end(range.start);
        let text = self.buffer.text();
        let line = &text[start..end];
        let inside = self.in_code_block(start);
        let lead = &line[..line.len() - line.trim_start().len()];
        let (at, new) = if is_fence(line) {
            // An opening fence starts the block at its indent; a closing one leaves it.
            (range, format!("\n{}", if inside { "" } else { lead }))
        } else if inside {
            let prev = text[..start.saturating_sub(1)]
                .rfind('\n')
                .map_or(0, |n| n + 1);
            let prev_blank = start > 0 && text[prev..start - 1].trim().is_empty();
            // Only at the block's open end: mid-block blank lines (between functions) stay code.
            let at_end = text[end..].trim().is_empty();
            if line.trim().is_empty() && prev_blank && at_end && range.end <= end {
                // Two blank lines: they become the closing fence.
                (prev..end, "```\n".to_owned())
            } else {
                let caret_lead = &text[start..range.start.max(start)];
                let keep = &caret_lead[..caret_lead.len() - caret_lead.trim_start().len()];
                (range, format!("\n{keep}"))
            }
        } else if shift {
            // A caret in the indent or the marker splits no item: a plain line break.
            let in_body = item_body(line).is_some_and(|(at, _)| range.start >= start + at);
            match continue_item(line) {
                Some(Continue::Item(prefix)) if in_body => (range, format!("\n{prefix}")),
                Some(Continue::Exit) if range.end <= end => (start..end, String::new()),
                _ => return false,
            }
        } else {
            return false;
        };
        self.edit(at, &new, Intent::Atomic, window, cx);
        self.buffer.end_step();
        // A line, not a send: the composer reads Shift-Enter as one.
        cx.emit(TextInputEvent::PressEnter {
            secondary: false,
            shift: true,
        });
        true
    }

    /// Tab (`out`: Shift-Tab): whole lines on a list or quote line, the code editor's rule in a code block; any
    /// other line leaves the key to the view around the field.
    fn md_indent(&mut self, out: bool, window: &mut Window, cx: &mut Context<Self>) {
        let head = self.buffer.head();
        let start = self.line_start(head);
        let line = &self.buffer.text()[start..self.line_end(head)];
        let item = item_marker(line.trim_start()).is_some();
        let code = is_fence(line) || self.in_code_block(start);
        if !self.is_editable() || self.buffer.marked().is_some() || !(item || code) {
            return cx.propagate();
        }
        self.indent_all(out, item, window, cx);
    }
}

pub(super) fn on_actions(el: Stateful<Div>, cx: &mut Context<TextInput>) -> Stateful<Div> {
    el.on_action(cx.listener(|this, _: &Indent, w, cx| this.md_indent(false, w, cx)))
        .on_action(cx.listener(|this, _: &Outdent, w, cx| this.md_indent(true, w, cx)))
}

#[cfg(test)]
mod tests {
    use super::{Continue, continue_item, item_marker};

    #[test]
    fn item_markers() {
        for (line, n) in [
            ("- a", 2),
            ("* a", 2),
            ("+ a", 2),
            ("> a", 2),
            ("1. a", 3),
            ("12) a", 4),
        ] {
            assert_eq!(item_marker(line), Some(n), "{line}");
        }
        for line in ["-a", "1.a", "a. b", "#  a", "", "1234567890. a"] {
            assert_eq!(item_marker(line), None, "{line}");
        }
    }

    #[test]
    fn shift_enter_continues_each_kind_of_item() {
        let item = |s: &str| Some(Continue::Item(s.to_owned()));
        assert_eq!(continue_item("- milk"), item("- "));
        assert_eq!(continue_item("  * nested"), item("  * "));
        assert_eq!(continue_item("1. one"), item("2. "));
        assert_eq!(continue_item("9) nine"), item("10) "));
        assert_eq!(continue_item("- [x] done"), item("- [ ] "));
        assert_eq!(continue_item("> said"), item("> "));
        assert_eq!(continue_item("plain"), None);
        assert_eq!(continue_item("# title"), None);
    }

    #[test]
    fn shift_enter_on_an_empty_item_exits() {
        for line in ["- ", "  1. ", "- [ ] ", ">  "] {
            assert_eq!(continue_item(line), Some(Continue::Exit), "{line:?}");
        }
    }
}
