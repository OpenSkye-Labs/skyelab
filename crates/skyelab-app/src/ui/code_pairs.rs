//! A code editor's language rules and auto-closed pairs, as gpui-component's code editor applied them
//! (`gpui-component input/language_config.rs`, gpui-base `base/state.rs` `auto_close_target`, `skip_over_target`,
//! `backspace`, `indent_of_next_line_at`): plain text has no brackets or pairs, JSON its own, Python opens a level
//! after a colon too, and every other language the default set.

use super::text_edit::Intent;
use super::text_input::TextInput;
use gpui::{Context, Window};
use std::ops::Range;

type Pairs = &'static [(&'static str, &'static str)];

const BRACKETS: Pairs = &[("(", ")"), ("[", "]"), ("{", "}")];
const PAIRS: Pairs = &[("(", ")"), ("[", "]"), ("{", "}"), ("\"", "\""), ("'", "'")];
const JSON_BRACKETS: Pairs = &[("{", "}"), ("[", "]")];
const JSON_PAIRS: Pairs = &[("{", "}"), ("[", "]"), ("\"", "\"")];
/// An opener pairs only before whitespace, the end of the text, or one of these.
const CLOSE_BEFORE: &str = ";:.,=}])>";

/// A language's editing rules.
pub(super) struct Rules {
    /// Pairs Enter splits and lines ending in an opener indent after.
    pub brackets: Pairs,
    /// Pairs typing closes.
    pub pairs: Pairs,
    /// Python's rule: a line ending in `{([:` opens a level, a closer after the caret drops one.
    pub python: bool,
}

/// The rules for a language named as `ui::syntax::language` gives it (an extension or a file name).
pub(super) fn rules(language: &str) -> Rules {
    let (brackets, pairs, python) = match language.to_lowercase().as_str() {
        "text" | "plain" | "plaintext" => (&[][..], &[][..], false),
        "json" | "jsonc" => (JSON_BRACKETS, JSON_PAIRS, false),
        "python" | "py" | "pyi" => (BRACKETS, PAIRS, true),
        _ => (BRACKETS, PAIRS, false),
    };
    Rules {
        brackets,
        pairs,
        python,
    }
}

impl Rules {
    pub fn opens_indent(&self, before: &str) -> bool {
        let before = before.trim_end();
        match self.python {
            true => before.ends_with(['{', '(', '[', ':']),
            false => self.brackets.iter().any(|(o, _)| before.ends_with(o)),
        }
    }

    pub fn closes_indent(&self, after: &str) -> bool {
        self.python && after.trim_start().starts_with(['}', ')', ']'])
    }
}

/// Whether the character before `at` is escaped: an odd run of backslashes ends there.
fn escaped(text: &str, at: usize) -> bool {
    text[..at].bytes().rev().take_while(|b| *b == b'\\').count() % 2 == 1
}

impl TextInput {
    pub(super) fn code_rules(&self) -> Option<Rules> {
        self.code.as_ref().map(|c| rules(c.syntax.language()))
    }

    /// A single typed character at a collapsed caret, in a code editor: steps over the same closer, or types the
    /// opener with its closer. True when it handled the keystroke.
    // shortcut: strings and comments are not told apart (theirs has no tree-sitter in our build, so its
    // not-in-string rules never apply either); upgrade with a syntax context if the app turns tree-sitter on.
    pub(super) fn type_paired(
        &mut self,
        range: &Range<usize>,
        typed: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(rules) = self.code_rules() else {
            return false;
        };
        let text = self.buffer.text();
        let at = range.start;
        if !range.is_empty() || self.buffer.range() != *range || typed.chars().count() != 1 {
            return false;
        }
        let closer = rules.pairs.iter().find_map(|(_, c)| {
            (text[at..].starts_with(c) && c.starts_with(typed) && !escaped(text, at)).then_some(*c)
        });
        if closer.is_some() {
            let to = at + typed.len();
            self.buffer.move_to(to);
            self.moved(window, cx);
            return true;
        }
        let next_ok = text[at..]
            .chars()
            .next()
            .is_none_or(|c| c.is_whitespace() || CLOSE_BEFORE.contains(c));
        let prev = text[..at].chars().next_back();
        let pair = rules.pairs.iter().find(|(o, c)| {
            *o == typed
                && next_ok
                && (o != c
                    || !(escaped(text, at)
                        || prev.is_some_and(|p| p.is_alphanumeric() || p == '_')))
        });
        let Some((open, close)) = pair else {
            return false;
        };
        let caret = at + open.len();
        self.edit(
            range.clone(),
            &format!("{open}{close}"),
            Intent::Typing,
            window,
            cx,
        );
        self.buffer.select(caret, caret);
        self.buffer.set_step_after(caret, caret);
        self.moved(window, cx);
        true
    }

    /// Backspace between an opener and its closer deletes both. True when it did.
    pub(super) fn delete_pair(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(rules) = self.code_rules() else {
            return false;
        };
        if self.buffer.has_extras() {
            return false;
        }
        let range = self.buffer.range();
        let text = self.buffer.text();
        let at = range.start;
        let Some(span) = rules.pairs.iter().find_map(|(o, c)| {
            let start = at.checked_sub(o.len())?;
            (range.is_empty()
                && text[..at].ends_with(o)
                && text[at..].starts_with(c)
                && !escaped(text, start))
            .then(|| start..at + c.len())
        }) else {
            return false;
        };
        self.edit(span, "", Intent::Backspace, window, cx);
        true
    }
}
