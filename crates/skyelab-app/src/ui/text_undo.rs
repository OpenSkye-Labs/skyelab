//! A buffer's undo history and its edits at several places at once. A step is one edit at one place or at every
//! cursor; steps of one kind that continue each other join into one run. No GPUI types.

use super::text_cursors::{Sel, merge};
use super::text_edit::{Buffer, Intent};
use super::text_tokens::{self, TokenSpan};
use std::ops::Range;

const MAX_STEPS: usize = 1000;
/// The text the undo history holds before its oldest steps go (the newest step stays, however big).
const MAX_UNDO_BYTES: usize = 64 << 20;

/// One place a step changed: `removed` became `inserted` at `start`, its offset in the text after the step (so undo
/// runs the parts from the last to the first, and redo from the first to the last).
pub(super) struct Part {
    start: usize,
    removed: String,
    inserted: String,
    /// The tokens the edit took, relative to `start`.
    gone: Vec<TokenSpan>,
}

pub(super) struct Step {
    /// By start.
    parts: Vec<Part>,
    /// Every selection as (anchor, head) before and after, the primary first.
    before: Vec<(usize, usize)>,
    after: Vec<(usize, usize)>,
    intent: Intent,
}

impl Step {
    /// A composition that ended as what it replaced: nothing to undo.
    pub(super) fn is_cancelled_composition(&self) -> bool {
        self.intent == Intent::Compose
            && self.parts.len() == 1
            && self.parts[0].removed == self.parts[0].inserted
            && self.parts[0].gone.is_empty()
    }
}

impl Buffer {
    /// The bytes of text the undo history holds.
    pub(super) fn undo_bytes(&self) -> usize {
        let step = |s: &Step| -> usize {
            s.parts
                .iter()
                .map(|p| p.removed.len() + p.inserted.len())
                .sum()
        };
        self.undo.iter().chain(&self.redo).map(step).sum()
    }

    /// Every selection as (anchor, head), the primary first.
    pub(super) fn selections(&self) -> Vec<(usize, usize)> {
        std::iter::once((self.anchor, self.head))
            .chain(self.extras.iter().map(|s| (s.anchor, s.head)))
            .collect()
    }

    /// Sets every selection (the primary first), joining those that meet unless `apart`.
    pub(super) fn set_selections(&mut self, all: &[(usize, usize)], apart: bool) {
        let mut sels: Vec<Sel> = (all.iter())
            .map(|&(anchor, head)| Sel {
                anchor,
                head,
                ..Sel::default()
            })
            .collect();
        if !apart {
            merge(&mut sels);
        }
        let primary = sels.remove(0);
        (self.anchor, self.head) = (primary.anchor, primary.head);
        self.extras = sels;
    }

    /// Records an edit at one place (`range` of the text before it), joined to the last step when it continues it.
    pub(super) fn record_one(
        &mut self,
        range: Range<usize>,
        removed: String,
        new: &str,
        gone: Vec<TokenSpan>,
        before: (usize, usize),
        intent: Intent,
    ) {
        let after = (self.anchor, self.head);
        let joined = self.joinable
            && gone.is_empty()
            && self.undo.last_mut().is_some_and(|last| {
                if last.intent != intent || last.parts.len() != 1 {
                    return false;
                }
                let part = &mut last.parts[0];
                let inserted = part.start..part.start + part.inserted.len();
                match intent {
                    Intent::Typing if removed.is_empty() && range.start == inserted.end => {
                        part.inserted.push_str(new);
                    }
                    // The macOS Korean input method rewrites the syllable it just typed instead of marking it.
                    Intent::Typing
                        if removed.chars().count() == 1
                            && range.end == inserted.end
                            && range.start >= inserted.start
                            && before == (range.end, range.end) =>
                    {
                        part.inserted.truncate(range.start - part.start);
                        part.inserted.push_str(new);
                    }
                    Intent::Backspace if new.is_empty() && range.end == part.start => {
                        part.removed.insert_str(0, &removed);
                        part.start = range.start;
                    }
                    Intent::DeleteForward if new.is_empty() && range.start == part.start => {
                        part.removed.push_str(&removed);
                    }
                    Intent::Compose if range == inserted => part.inserted = new.to_owned(),
                    _ => return false,
                }
                last.after = vec![after];
                true
            });
        let clean = gone.is_empty();
        if !joined {
            let part = Part {
                start: range.start,
                removed,
                inserted: new.to_owned(),
                gone,
            };
            self.push_step(vec![part], vec![before], vec![after], intent);
        }
        self.joinable = intent != Intent::Atomic && clean;
    }

    fn push_step(
        &mut self,
        parts: Vec<Part>,
        before: Vec<(usize, usize)>,
        after: Vec<(usize, usize)>,
        intent: Intent,
    ) {
        if self.undo.len() == MAX_STEPS {
            self.undo.remove(0);
        }
        self.undo.push(Step {
            parts,
            before,
            after,
            intent,
        });
        while self.undo.len() > 1 && self.undo_bytes() > MAX_UNDO_BYTES {
            self.undo.remove(0);
        }
    }

    /// Replaces each of `edits` (apart from each other; the primary selection's first) as one undo step whose undo
    /// puts back `before`. Each selection then is a caret after its new text, joined where they meet, unless `after`
    /// gives the selections to leave (kept apart, as an indent leaves them). False when nothing changed.
    pub(super) fn replace_ranges(
        &mut self,
        edits: &[(Range<usize>, String)],
        before: Vec<(usize, usize)>,
        after: Option<Vec<(usize, usize)>>,
        intent: Intent,
    ) -> bool {
        self.marked = None;
        let mut order: Vec<usize> = (0..edits.len()).collect();
        order.sort_by_key(|&i| edits[i].0.start);
        debug_assert!(
            order
                .windows(2)
                .all(|w| edits[w[0]].0.end <= edits[w[1]].0.start)
        );
        let mut parts = Vec::new();
        let mut part_of = vec![None; edits.len()];
        // shortcut: past the change log's 256 entries the folds drop and the line map rebuilds whole; log one change per
        // step if a real file needs more cursors.
        for &i in order.iter().rev() {
            let (range, new) = (&edits[i].0, edits[i].1.as_str());
            if self.text[range.clone()] == *new {
                continue;
            }
            let removed = self.text[range.clone()].to_owned();
            self.text.replace_range(range.clone(), new);
            self.changed(range.start, range.len(), new.len());
            let gone = text_tokens::edit(&mut self.spans, range, new.len());
            part_of[i] = Some(parts.len());
            parts.push(Part {
                start: range.start,
                removed,
                inserted: new.to_owned(),
                gone,
            });
        }
        // Each edit's place in the text after all of them, and the caret after its new text.
        let mut shift = 0isize;
        let mut carets = vec![(0, 0); edits.len()];
        for &i in &order {
            let (range, new) = (&edits[i].0, &edits[i].1);
            let at = (range.start as isize + shift) as usize;
            if let Some(p) = part_of[i] {
                parts[p].start = at;
            }
            carets[i] = (at + new.len(), at + new.len());
            shift += new.len() as isize - range.len() as isize;
        }
        parts.reverse();
        let apart = after.is_some();
        let after = after.unwrap_or(carets);
        self.set_selections(&after, apart);
        if parts.is_empty() {
            return false;
        }
        self.redo.clear();
        let clean = parts.iter().all(|p| p.gone.is_empty());
        let after = self.selections();
        // A cursor whose edit changed nothing ends the run, as gpui-base's no-op change (`undo_manager.rs:104`).
        let whole = parts.len() == edits.len();
        if !(self.joinable && clean && whole && self.join(&parts, &after, intent)) {
            self.push_step(parts, before, after, intent);
        }
        self.joinable = intent != Intent::Atomic && clean;
        true
    }

    /// Joins `parts` (an edit at several cursors, at their places after it) to the last step when each continues
    /// that step's part at the same cursor, as gpui-base's `is_adjacent_batch` (`input/base/undo_manager.rs:420`).
    fn join(&mut self, parts: &[Part], after: &[(usize, usize)], intent: Intent) -> bool {
        let Some(last) = self.undo.last_mut() else {
            return false;
        };
        if last.intent != intent || last.parts.len() != parts.len() {
            return false;
        }
        // Where each new part stood before its own edit: its start less what the parts before it added.
        let mut shift = 0isize;
        let mut was = Vec::with_capacity(parts.len());
        for p in parts {
            was.push((p.start as isize - shift) as usize);
            shift += p.inserted.len() as isize - p.removed.len() as isize;
        }
        let continues = last.parts.iter().zip(parts).zip(&was).all(|((l, p), &at)| {
            let line = |t: &str| t.contains(['\n', '\r']);
            match intent {
                Intent::Typing => {
                    p.removed.is_empty() && !line(&p.inserted) && at == l.start + l.inserted.len()
                }
                Intent::Backspace => p.inserted.is_empty() && at + p.removed.len() == l.start,
                Intent::DeleteForward => p.inserted.is_empty() && at == l.start,
                _ => false,
            }
        });
        if !continues {
            return false;
        }
        for ((l, p), &at) in last.parts.iter_mut().zip(parts).zip(&was) {
            match intent {
                Intent::Typing => l.inserted.push_str(&p.inserted),
                Intent::Backspace => {
                    l.removed.insert_str(0, &p.removed);
                    l.start = at;
                }
                _ => l.removed.push_str(&p.removed),
            }
        }
        // Then every part's start moves by what the new parts before it added.
        let mut shift = 0isize;
        for (l, p) in last.parts.iter_mut().zip(parts) {
            l.start = (l.start as isize + shift) as usize;
            shift += p.inserted.len() as isize - p.removed.len() as isize;
        }
        last.after = after.to_vec();
        true
    }

    /// The selection the last undo step leaves on redo, when its edit set one of its own (a block indent).
    pub(super) fn set_step_after(&mut self, anchor: usize, head: usize) {
        if let Some(step) = self.undo.last_mut() {
            step.after = vec![(anchor, head)];
        }
    }

    pub(super) fn undo(&mut self) -> bool {
        let Some(step) = self.undo.pop() else {
            return false;
        };
        for p in step.parts.iter().rev() {
            let end = p.start + p.inserted.len();
            self.text.replace_range(p.start..end, &p.removed);
            self.changed(p.start, p.inserted.len(), p.removed.len());
            text_tokens::edit(&mut self.spans, &(p.start..end), p.removed.len());
            text_tokens::restore(&mut self.spans, &p.gone, p.start);
        }
        self.set_selections(&step.before, false);
        self.unmark();
        self.redo.push(step);
        true
    }

    pub(super) fn redo(&mut self) -> bool {
        let Some(step) = self.redo.pop() else {
            return false;
        };
        for p in &step.parts {
            let end = p.start + p.removed.len();
            self.text.replace_range(p.start..end, &p.inserted);
            self.changed(p.start, p.removed.len(), p.inserted.len());
            text_tokens::edit(&mut self.spans, &(p.start..end), p.inserted.len());
        }
        self.set_selections(&step.after, false);
        self.unmark();
        self.undo.push(step);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::code_edits::share;
    use super::super::text_edit::{Buffer, Intent, MAX_CODE_INSERT};

    /// "aaa\nbbb\nccc" with carets at the given offsets, the first the primary.
    fn at(carets: &[usize]) -> Buffer {
        let mut b = Buffer::default();
        b.set_text("aaa\nbbb\nccc");
        let all: Vec<_> = carets.iter().map(|&c| (c, c)).collect();
        b.set_selections(&all, false);
        b
    }

    fn edit(b: &mut Buffer, edits: &[(std::ops::Range<usize>, &str)], intent: Intent) -> bool {
        let before = b.selections();
        let edits: Vec<_> = edits
            .iter()
            .map(|(r, t)| (r.clone(), t.to_string()))
            .collect();
        b.replace_ranges(&edits, before, None, intent)
    }

    #[test]
    fn parts_of_different_lengths_undo_and_redo_in_order() {
        let mut b = at(&[5, 1, 9]);
        assert!(edit(
            &mut b,
            &[(5..6, "XYZ"), (1..2, ""), (9..9, "Q")],
            Intent::Atomic
        ));
        assert_eq!(b.text(), "aa\nbXYZb\ncQcc");
        assert_eq!(b.selections(), [(7, 7), (1, 1), (11, 11)]);
        assert!(b.undo());
        assert_eq!(b.text(), "aaa\nbbb\nccc");
        assert_eq!(b.selections(), [(5, 5), (1, 1), (9, 9)]);
        assert!(b.redo());
        assert_eq!(b.text(), "aa\nbXYZb\ncQcc");
        assert_eq!(b.selections(), [(7, 7), (1, 1), (11, 11)]);
    }

    #[test]
    fn an_unchanged_edit_beside_a_changed_one_at_the_same_start() {
        let mut b = at(&[4, 8]);
        assert!(edit(&mut b, &[(4..4, ""), (4..5, "Z")], Intent::Atomic));
        assert_eq!(b.text(), "aaa\nZbb\nccc");
        assert!(b.undo());
        assert_eq!(b.text(), "aaa\nbbb\nccc");
    }

    #[test]
    fn typing_and_backspace_runs_at_every_caret_join() {
        let mut b = at(&[1, 5]);
        edit(&mut b, &[(1..1, "x"), (5..5, "x")], Intent::Typing);
        edit(&mut b, &[(2..2, "y"), (7..7, "y")], Intent::Typing);
        assert_eq!(b.text(), "axyaa\nbxybb\nccc");
        assert!(b.undo());
        assert_eq!(b.text(), "aaa\nbbb\nccc");
        assert!(!b.undo(), "one step");
        let mut b = at(&[3, 7]);
        edit(&mut b, &[(2..3, ""), (6..7, "")], Intent::Backspace);
        edit(&mut b, &[(1..2, ""), (4..5, "")], Intent::Backspace);
        assert_eq!(b.text(), "a\nb\nccc");
        assert!(b.undo());
        assert_eq!(b.text(), "aaa\nbbb\nccc");
        assert_eq!(b.selections(), [(3, 3), (7, 7)]);
        assert!(!b.undo(), "one step");
    }

    #[test]
    fn typing_at_another_place_starts_a_step() {
        let mut b = at(&[1, 5]);
        edit(&mut b, &[(1..1, "x"), (5..5, "x")], Intent::Typing);
        edit(&mut b, &[(1..1, "y"), (6..6, "y")], Intent::Typing);
        assert!(b.undo());
        assert_eq!(b.text(), "axaa\nbxbb\nccc");
    }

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
