//! A code editor's brace folds, as gpui-component's syntect highlighter offered them and gpui-base's fold map kept
//! them: a `{` line and its `}` line at least two lines apart fold, braces in quotes and in `//` or `#` comments left
//! out; folding hides the lines between them. A fold is kept in bytes (its first line's start, its last line's
//! end), so an edit moves it as it moves the colors, and an edit that touches its lines drops it.

use super::text_edit::{Buffer, Change};
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Fold {
    /// The `{` line's start and the `}` line's end, in bytes.
    pub start: usize,
    pub end: usize,
}

/// The folds `text` offers, by their `{` line, one per line.
pub(super) fn candidates(text: &str) -> Vec<Fold> {
    let mut starts: Vec<usize> = Vec::new();
    let mut lines: Vec<(usize, usize)> = Vec::new();
    let mut out: Vec<(usize, usize)> = Vec::new();
    let mut from = 0;
    for (n, raw) in text.split('\n').enumerate() {
        lines.push((from, from + raw.strip_suffix('\r').unwrap_or(raw).len()));
        from += raw.len() + 1;
        let mut chars = raw.chars().peekable();
        let (mut quote, mut escaped) = (None, false);
        while let Some(c) = chars.next() {
            match quote {
                Some(open) => {
                    if escaped {
                        escaped = false;
                    } else if c == '\\' {
                        escaped = true;
                    } else if c == open {
                        quote = None;
                    }
                }
                None => match c {
                    '/' if chars.peek() == Some(&'/') => break,
                    '#' => break,
                    '"' | '\'' | '`' => quote = Some(c),
                    '{' => starts.push(n),
                    '}' => {
                        if let Some(s) = starts.pop()
                            && n - s >= 2
                        {
                            out.push((s, n));
                        }
                    }
                    _ => {}
                },
            }
        }
    }
    out.sort_by_key(|r| r.0);
    out.dedup_by_key(|r| r.0);
    out.into_iter()
        .map(|(s, e)| Fold {
            start: lines[s].0,
            end: lines[e].1,
        })
        .collect()
}

/// Moves `folds` by one change: one after it shifts, one whose lines it touches goes.
pub(super) fn shift(folds: &mut Vec<Fold>, c: &Change) {
    let (start, end) = (c.start, c.start + c.removed);
    folds.retain_mut(|f| {
        if end < f.start {
            f.start = f.start - c.removed + c.inserted;
            f.end = f.end - c.removed + c.inserted;
            true
        } else {
            start > f.end
        }
    });
}

/// The folds a user closed.
#[derive(Default)]
pub(super) struct Folds {
    pub folded: Vec<Fold>,
    version: Option<u64>,
    candidates_seen: u64,
}

impl Folds {
    /// Follows `buffer`'s changes, and keeps only folds still offered once `candidates` (generation `generation`)
    /// were made again.
    pub fn sync(&mut self, buffer: &Buffer, candidates: &[Fold], generation: u64) {
        if self.version != Some(buffer.version()) {
            match self.version.and_then(|v| buffer.changes_since(v)) {
                Some(changes) => changes.iter().for_each(|c| shift(&mut self.folded, c)),
                None => self.folded.clear(),
            }
            self.version = Some(buffer.version());
        }
        if self.candidates_seen != generation {
            self.candidates_seen = generation;
            self.folded
                .retain(|f| candidates.iter().any(|c| c.start == f.start));
        }
    }

    pub fn toggle(&mut self, fold: Fold) {
        match self.folded.iter().position(|f| f.start == fold.start) {
            Some(i) => {
                self.folded.remove(i);
            }
            None => {
                self.folded.push(fold);
                self.folded.sort_by_key(|f| f.start);
            }
        }
    }

    pub fn is_folded(&self, start: usize) -> bool {
        self.folded.iter().any(|f| f.start == start)
    }
}

/// The lines folds hide, given the line of a byte: between each fold's first and last line, merged.
pub(super) fn hidden_lines(folded: &[Fold], line_of: impl Fn(usize) -> usize) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    for f in folded {
        let (s, e) = (line_of(f.start) + 1, line_of(f.end));
        if s >= e {
            continue;
        }
        match out.last_mut() {
            Some(last) if s <= last.end => last.end = last.end.max(e),
            _ => out.push(s..e),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<(usize, usize)> {
        let line = |b: usize| text[..b].matches('\n').count();
        candidates(text)
            .iter()
            .map(|f| (line(f.start), line(f.end)))
            .collect()
    }

    /// gpui-component's own cases for its `brace_fold_ranges` (`syntect_backend.rs` tests).
    #[test]
    fn braces_outside_strings_and_comments_fold() {
        let text = "fn a() {\n    let s = \"}\";\n    // }\n    x\n}\nfn b() {\n}\n";
        assert_eq!(lines(text), [(0, 4)]);
        assert_eq!(lines("a {\n b {\n  c\n }\n}\n"), [(0, 4), (1, 3)]);
        assert_eq!(lines("# {\nx {\n\n}"), [(1, 3)]);
        assert_eq!(lines("s = '{'\nt = `{\n`\n"), []);
        assert_eq!(lines("a {\r\n\r\n}\r\n"), [(0, 2)]);
    }

    #[test]
    fn edits_shift_or_drop_folds() {
        let f = Fold { start: 10, end: 20 };
        let c = |start, removed, inserted| Change {
            version: 0,
            start,
            removed,
            inserted,
        };
        let after = |change: Change| {
            let mut v = vec![f];
            shift(&mut v, &change);
            v
        };
        assert_eq!(after(c(2, 1, 4)), [Fold { start: 13, end: 23 }]);
        assert_eq!(
            after(c(9, 1, 0)),
            [],
            "the line break before its first line"
        );
        assert_eq!(after(c(10, 0, 1)), [], "its first line");
        assert_eq!(after(c(20, 0, 1)), [], "its last line's end");
        assert_eq!(after(c(21, 0, 1)), [f], "the next line");
    }

    #[test]
    fn hidden_lines_merge_nested_folds() {
        let line = |b: usize| b / 10;
        let folds = [
            Fold { start: 0, end: 80 },
            Fold { start: 20, end: 50 },
            Fold {
                start: 100,
                end: 110,
            },
        ];
        assert_eq!(hidden_lines(&folds, line), vec![(1..8)]);
    }
}
