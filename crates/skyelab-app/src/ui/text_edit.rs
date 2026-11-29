//! The text of a field and every edit to it, with no GPUI types: offsets are bytes, the caret moves by grapheme
//! cluster, and undo steps are runs of one kind of edit.

use super::text_tokens::{self, TokenSpan};
use std::{borrow::Cow, ops::Range};
use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation as _};

/// The most one paste, accessibility `SetValue` or platform insert adds: a field shapes its whole line each frame.
pub(super) const MAX_INSERT: usize = 64 * 1024;
/// A code editor's insert cap: the file preview's own (`MAX_TEXT_BYTES`), since it builds only the rows in view.
pub(super) const MAX_CODE_INSERT: usize = skyelab_core::files::MAX_TEXT_BYTES as usize;
const MAX_STEPS: usize = 1000;
/// The text the undo history holds before its oldest steps go (the newest step stays, however big).
const MAX_UNDO_BYTES: usize = 64 << 20;
/// Changes kept for views that catch up with the text (a code editor's line map and colors).
const MAX_CHANGES: usize = 256;

/// One edit to the text: `removed` bytes at `start` became `inserted` bytes. `version` is the text's after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Change {
    pub version: u64,
    pub start: usize,
    pub removed: usize,
    pub inserted: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Intent {
    Typing,
    Backspace,
    DeleteForward,
    Compose,
    Atomic,
}

struct Step {
    start: usize,
    removed: String,
    inserted: String,
    /// (anchor, head) before and after.
    before: (usize, usize),
    after: (usize, usize),
    intent: Intent,
    /// The tokens the edit took, relative to `start`.
    gone: Vec<TokenSpan>,
}

#[derive(Default)]
pub(super) struct Buffer {
    text: String,
    anchor: usize,
    head: usize,
    marked: Option<Range<usize>>,
    undo: Vec<Step>,
    redo: Vec<Step>,
    joinable: bool,
    spans: Vec<TokenSpan>,
    /// Counts every change to the text, so a frame can tell it drew this one.
    version: u64,
    changes: std::collections::VecDeque<Change>,
    /// A code editor's other selections ([`super::text_cursors`]); every single-selection change drops them.
    pub(super) extras: Vec<super::text_cursors::Sel>,
}

/// What an insert of `text` adds: one line, at most [`MAX_INSERT`].
pub(super) fn fit(text: &str) -> Cow<'_, str> {
    match one_line(text) {
        Cow::Borrowed(text) => Cow::Borrowed(clip(text)),
        Cow::Owned(text) => Cow::Owned(clip(&text).to_owned()),
    }
}

/// What an insert into a text area adds: its line breaks as `\n`, at most [`MAX_INSERT`].
pub(super) fn fit_lines(text: &str) -> Cow<'_, str> {
    match line_breaks(text) {
        Cow::Borrowed(text) => Cow::Borrowed(clip(text)),
        Cow::Owned(text) => Cow::Owned(clip(&text).to_owned()),
    }
}

/// `text` with every `\r\n` and lone `\r` as `\n`.
pub(super) fn line_breaks(text: &str) -> Cow<'_, str> {
    if text.contains('\r') {
        Cow::Owned(text.replace("\r\n", "\n").replace('\r', "\n"))
    } else {
        Cow::Borrowed(text)
    }
}

/// `text` without what a single line can't hold.
pub(super) fn one_line(text: &str) -> Cow<'_, str> {
    if text.contains(['\n', '\r', '\t']) {
        Cow::Owned(text.replace(['\n', '\r', '\t'], ""))
    } else {
        Cow::Borrowed(text)
    }
}

/// The first [`MAX_INSERT`] bytes of `text`, cut between grapheme clusters (between characters when one cluster alone
/// is longer).
pub(super) fn clip(text: &str) -> &str {
    clip_to(text, MAX_INSERT)
}

/// The first `max` bytes of `text`, cut as [`clip`] cuts.
pub(super) fn clip_to(text: &str, max: usize) -> &str {
    if text.len() <= max {
        return text;
    }
    let at = text.floor_char_boundary(max);
    let mut cursor = GraphemeCursor::new(at, text.len(), true);
    let cut = match cursor.is_boundary(text, 0) {
        Ok(false) => cursor.prev_boundary(text, 0).ok().flatten().unwrap_or(0),
        _ => at,
    };
    &text[..if cut == 0 { at } else { cut }]
}

/// What a double click joins into one word; an ideograph or a kana stands alone.
fn is_word(c: char) -> bool {
    let spaced = c < '\u{2E80}' || ('\u{AC00}'..='\u{D7A3}').contains(&c);
    c == '_' || (c.is_alphanumeric() && spaced) || ('\u{0300}'..='\u{036F}').contains(&c)
}

/// The bytes of a UTF-16 range of `text`, widened to whole characters and clamped to it.
pub(super) fn bytes_of_utf16(text: &str, range: &Range<usize>) -> Range<usize> {
    let (from, to) = (range.start.min(range.end), range.start.max(range.end));
    let (mut start, mut end) = (None, None);
    let mut units = 0;
    for (i, c) in text.char_indices() {
        let next = units + c.len_utf16();
        if start.is_none() && from < next {
            start = Some(i);
        }
        if end.is_none() && to <= units {
            end = Some(i);
        }
        units = next;
    }
    let len = text.len();
    let start = start.unwrap_or(len);
    if from == to {
        return start..start;
    }
    start..end.unwrap_or(len).max(start)
}

impl Buffer {
    pub(super) fn text(&self) -> &str {
        &self.text
    }

    pub(super) fn head(&self) -> usize {
        self.head
    }

    pub(super) fn anchor(&self) -> usize {
        self.anchor
    }

    pub(super) fn range(&self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }

    pub(super) fn spans(&self) -> &[TokenSpan] {
        &self.spans
    }

    /// Tokens over the text as it is; the caller checked them against it.
    pub(super) fn set_spans(&mut self, spans: Vec<TokenSpan>) {
        self.spans = spans;
    }

    pub(super) fn marked(&self) -> Option<Range<usize>> {
        self.marked.clone()
    }

    /// New text from the program: the caret at its end, nothing to undo.
    pub(super) fn set_text(&mut self, text: &str) {
        *self = Self {
            text: text.to_owned(),
            version: self.version + 1,
            ..Self::default()
        };
        self.anchor = self.text.len();
        self.head = self.anchor;
    }

    pub(super) fn snap(&self, offset: usize) -> usize {
        let offset = self.text.floor_char_boundary(offset);
        if self.is_token_edge(offset) {
            return offset;
        }
        match GraphemeCursor::new(offset, self.text.len(), true).is_boundary(&self.text, 0) {
            Ok(false) => self.prev_grapheme(offset),
            _ => offset,
        }
    }

    /// `offset` moved out of a token: to its start (`left`) or end.
    pub(super) fn out_of_token(&self, offset: usize, left: bool) -> usize {
        text_tokens::out_of(&self.spans, offset, left)
    }

    pub(super) fn version(&self) -> u64 {
        self.version
    }

    /// The changes after `version`, oldest first; `None` when they are no longer all known (new text was set, or
    /// more changes passed than the log keeps).
    pub(super) fn changes_since(&self, version: u64) -> Option<Vec<Change>> {
        let after: Vec<Change> = self
            .changes
            .iter()
            .filter(|c| c.version > version)
            .copied()
            .collect();
        let known = version + after.len() as u64 == self.version;
        known.then_some(after)
    }

    fn changed(&mut self, start: usize, removed: usize, inserted: usize) {
        self.version += 1;
        if self.changes.len() == MAX_CHANGES {
            self.changes.pop_front();
        }
        self.changes.push_back(Change {
            version: self.version,
            start,
            removed,
            inserted,
        });
    }

    /// The bytes of text the undo history holds.
    pub(super) fn undo_bytes(&self) -> usize {
        let step = |s: &Step| s.removed.len() + s.inserted.len();
        self.undo.iter().chain(&self.redo).map(step).sum()
    }

    /// A token's edges are caret stops even where Unicode joins across them (an accent typed after a chip).
    fn is_token_edge(&self, offset: usize) -> bool {
        self.spans
            .iter()
            .any(|s| s.range().start == offset || s.range().end == offset)
    }

    /// The token edge nearest `from` strictly between `from` and `to`, either direction.
    fn edge_between(&self, from: usize, to: usize) -> Option<usize> {
        let edges = self
            .spans
            .iter()
            .flat_map(|s| [s.range().start, s.range().end]);
        let (lo, hi) = (from.min(to), from.max(to));
        let inside = edges.filter(|&e| lo < e && e < hi);
        if to < from {
            inside.max()
        } else {
            inside.min()
        }
    }

    /// The grapheme before `offset`; a token is one.
    pub(super) fn prev_grapheme(&self, offset: usize) -> usize {
        let at = GraphemeCursor::new(offset, self.text.len(), true)
            .prev_boundary(&self.text, 0)
            .ok()
            .flatten()
            .unwrap_or(0);
        self.edge_between(offset, at)
            .unwrap_or_else(|| self.out_of_token(at, true))
    }

    pub(super) fn next_grapheme(&self, offset: usize) -> usize {
        let at = GraphemeCursor::new(offset, self.text.len(), true)
            .next_boundary(&self.text, 0)
            .ok()
            .flatten()
            .unwrap_or(self.text.len());
        self.edge_between(offset, at)
            .unwrap_or_else(|| self.out_of_token(at, false))
    }

    /// The start of the word before `offset`.
    pub(super) fn prev_word(&self, offset: usize) -> usize {
        let at = self.text[..offset]
            .split_word_bound_indices()
            .rfind(|(_, s)| !s.trim().is_empty())
            .map_or(0, |(i, _)| i);
        self.out_of_token(at, true)
    }

    /// The end of the word after `offset`.
    pub(super) fn next_word(&self, offset: usize) -> usize {
        let at = self.text[offset..]
            .split_word_bound_indices()
            .find(|(_, s)| !s.trim().is_empty())
            .map_or(self.text.len(), |(i, s)| offset + i + s.len());
        self.out_of_token(at, false)
    }

    /// The end of the run of spaces at `offset`, or `offset` when it isn't at one.
    pub(super) fn spaces_end(&self, offset: usize) -> usize {
        self.text.len() - self.text[offset..].trim_start().len()
    }

    /// What a double click at `offset` selects: a word, a run of spaces, or one other character.
    pub(super) fn word_at(&self, offset: usize) -> Range<usize> {
        if let Some(s) = self.spans.iter().find(|s| s.range().contains(&offset)) {
            return s.range();
        }
        let mut start = self.snap(offset);
        if start == self.text.len() {
            start = self.prev_grapheme(start);
        }
        let Some(c) = self.text[start..].chars().next() else {
            return 0..0;
        };
        let same: fn(char) -> bool = if is_word(c) {
            is_word
        } else if c.is_whitespace() {
            char::is_whitespace
        } else {
            return start..self.next_grapheme(start);
        };
        let before = self.text[..start].trim_end_matches(same).len();
        before..self.text.len() - self.text[start..].trim_start_matches(same).len()
    }

    pub(super) fn to_utf16(&self, offset: usize) -> usize {
        self.text[..offset].encode_utf16().count()
    }

    pub(super) fn bytes_of_utf16(&self, range: &Range<usize>) -> Range<usize> {
        bytes_of_utf16(&self.text, range)
    }

    /// A caret move ends the undo step being typed. A selection never ends inside a token: it grows to cover it.
    pub(super) fn select(&mut self, anchor: usize, head: usize) {
        self.extras.clear();
        let (anchor, head) = (self.snap(anchor), self.snap(head));
        if anchor == head {
            let at = self.out_of_token(head, false);
            (self.anchor, self.head) = (at, at);
            return self.end_step();
        }
        let forward = anchor <= head;
        (self.anchor, self.head) = (
            self.out_of_token(anchor, forward),
            self.out_of_token(head, !forward),
        );
        self.end_step();
    }

    /// The primary's ends as they are, keeping the extras.
    pub(super) fn set_primary(&mut self, anchor: usize, head: usize) {
        debug_assert!(self.text.is_char_boundary(anchor) && self.text.is_char_boundary(head));
        (self.anchor, self.head) = (anchor, head);
    }

    pub(super) fn move_to(&mut self, offset: usize) {
        self.select(offset, offset);
    }

    pub(super) fn select_to(&mut self, offset: usize) {
        self.select(self.anchor, offset);
    }

    /// Ends the undo step being typed where the caret is.
    pub(super) fn end_step(&mut self) {
        self.joinable = false;
    }

    /// Replaces `range` (byte offsets on character boundaries) and puts the caret after `new`. False when that
    /// changes nothing.
    pub(super) fn replace(&mut self, range: Range<usize>, new: &str, intent: Intent) -> bool {
        // shortcut: an edit acts at the primary only and drops the extra cursors, until edits run at every cursor.
        self.extras.clear();
        let range = text_tokens::grown(&self.spans, range);
        self.marked = None;
        if self.text[range.clone()] == *new {
            self.select(range.end, range.end);
            return false;
        }
        let before = (self.anchor, self.head);
        let removed = self.text[range.clone()].to_owned();
        self.text.replace_range(range.clone(), new);
        self.changed(range.start, range.len(), new.len());
        let gone = text_tokens::edit(&mut self.spans, &range, new.len());
        self.head = range.start + new.len();
        self.anchor = self.head;
        self.redo.clear();
        let after = (self.anchor, self.head);
        let joined = self.joinable
            && gone.is_empty()
            && self.undo.last_mut().is_some_and(|last| {
                if last.intent != intent {
                    return false;
                }
                let inserted = last.start..last.start + last.inserted.len();
                match intent {
                    Intent::Typing if removed.is_empty() && range.start == inserted.end => {
                        last.inserted.push_str(new);
                    }
                    // The macOS Korean input method rewrites the syllable it just typed instead of marking it.
                    Intent::Typing
                        if removed.chars().count() == 1
                            && range.end == inserted.end
                            && range.start >= inserted.start
                            && before == (range.end, range.end) =>
                    {
                        last.inserted.truncate(range.start - last.start);
                        last.inserted.push_str(new);
                    }
                    Intent::Backspace if new.is_empty() && range.end == last.start => {
                        last.removed.insert_str(0, &removed);
                        last.start = range.start;
                    }
                    Intent::DeleteForward if new.is_empty() && range.start == last.start => {
                        last.removed.push_str(&removed);
                    }
                    Intent::Compose if range == inserted => last.inserted = new.to_owned(),
                    _ => return false,
                }
                last.after = after;
                true
            });
        if !joined {
            if self.undo.len() == MAX_STEPS {
                self.undo.remove(0);
            }
            self.undo.push(Step {
                start: range.start,
                removed,
                inserted: new.to_owned(),
                before,
                after,
                intent,
                gone: gone.clone(),
            });
        }
        self.joinable = intent != Intent::Atomic && gone.is_empty();
        while self.undo.len() > 1 && self.undo_bytes() > MAX_UNDO_BYTES {
            self.undo.remove(0);
        }
        true
    }

    /// One step of an IME composition: `new` replaces `range` and stays marked; `caret` is a byte range inside `new`.
    pub(super) fn compose(
        &mut self,
        range: Range<usize>,
        new: &str,
        caret: Option<Range<usize>>,
    ) -> bool {
        let range = text_tokens::grown(&self.spans, range);
        let continues = self.marked.as_ref() == Some(&range);
        self.joinable &= continues;
        let changed = self.replace(range.clone(), new, Intent::Compose);
        self.joinable = true;
        // A composition cancelled back to what it replaced is nothing to undo.
        if self
            .undo
            .pop_if(|s| s.intent == Intent::Compose && s.removed == s.inserted && s.gone.is_empty())
            .is_some()
        {
            self.joinable = false;
        }
        self.marked = (!new.is_empty()).then(|| range.start..range.start + new.len());
        if let Some(caret) = caret {
            self.anchor = range.start + new.floor_char_boundary(caret.start);
            self.head = range.start + new.floor_char_boundary(caret.end);
        }
        changed
    }

    /// Text the input method commits.
    pub(super) fn commit(&mut self, range: Range<usize>, new: &str) -> bool {
        let changed = self.compose(range, new, None);
        self.unmark();
        changed
    }

    pub(super) fn unmark(&mut self) {
        self.marked = None;
        self.joinable = false;
    }

    /// The selection the last undo step leaves on redo, when its edit set one of its own (a block indent).
    pub(super) fn set_step_after(&mut self, anchor: usize, head: usize) {
        if let Some(step) = self.undo.last_mut() {
            step.after = (anchor, head);
        }
    }

    pub(super) fn undo(&mut self) -> bool {
        self.extras.clear();
        let Some(step) = self.undo.pop() else {
            return false;
        };
        let end = step.start + step.inserted.len();
        self.text.replace_range(step.start..end, &step.removed);
        self.changed(step.start, step.inserted.len(), step.removed.len());
        text_tokens::edit(&mut self.spans, &(step.start..end), step.removed.len());
        text_tokens::restore(&mut self.spans, &step.gone, step.start);
        (self.anchor, self.head) = step.before;
        self.unmark();
        self.redo.push(step);
        true
    }

    pub(super) fn redo(&mut self) -> bool {
        self.extras.clear();
        let Some(step) = self.redo.pop() else {
            return false;
        };
        let end = step.start + step.removed.len();
        self.text.replace_range(step.start..end, &step.inserted);
        self.changed(step.start, step.removed.len(), step.inserted.len());
        text_tokens::edit(&mut self.spans, &(step.start..end), step.inserted.len());
        (self.anchor, self.head) = step.after;
        self.unmark();
        self.undo.push(step);
        true
    }
}
