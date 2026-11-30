//! Where a text area's paragraph breaks into rows, with no GPUI text system: the caller measures. The rule is the one
//! the old kit's textarea used, so the areas wrap where they did: break at a Unicode line-break opportunity (UAX #14)
//! that ends a grapheme cluster, inside a word only when the word alone is wider than the row, and indent every
//! continuation row by the paragraph's leading spaces.

use gpui::{LineWrapper, Pixels};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation as _;

/// Rows of one paragraph and the leading spaces its continuation rows are indented by.
#[derive(Debug, PartialEq)]
pub(super) struct Wrapped {
    pub rows: Vec<Range<usize>>,
    pub indent: usize,
}

/// How many leading candidates fit, by exponential then binary search; `None` when a probe gives up.
fn fitting_count(count: usize, mut fits: impl FnMut(usize) -> Option<bool>) -> Option<usize> {
    let (mut low, mut high) = (0, 1);
    while high <= count && fits(high - 1)? {
        low = high;
        if high == count {
            break;
        }
        high = (high * 2).min(count);
    }
    while low + 1 < high {
        let mid = (low + high) / 2;
        if fits(mid - 1)? {
            low = mid;
        } else {
            high = mid;
        }
    }
    Some(low)
}

/// `text` (one paragraph, no line break) in rows at most `width` wide, `measure` giving a byte range's width. No row
/// breaks inside an `atomic` range (an inline token).
pub(super) fn wrap(
    text: &str,
    width: Pixels,
    atomic: &[Range<usize>],
    mut measure: impl FnMut(Range<usize>) -> Pixels,
) -> Wrapped {
    let indent = text
        .chars()
        .take_while(|&c| c == ' ')
        .count()
        .min(LineWrapper::MAX_INDENT as usize);
    let mut rows = Vec::new();
    if text.is_empty() {
        return Wrapped {
            rows: std::iter::once(0..0).collect(),
            indent: 0,
        };
    }
    let indent_width = measure(0..indent);
    let outside = |at: &usize| !atomic.iter().any(|a| a.start < *at && *at < a.end);
    let ends: Vec<usize> = text
        .grapheme_indices(true)
        .map(|(at, g)| at + g.len())
        .filter(outside)
        .collect();
    let words: Vec<usize> = unicode_linebreak::linebreaks(text)
        .map(|(at, _)| at)
        .filter(|at| ends.binary_search(at).is_ok())
        .collect();
    // A word probe measures at most this far, so one huge word isn't shaped whole for every row.
    const WORD_PROBE: usize = 256;
    let (mut first, mut start) = (0, 0);
    while first < ends.len() {
        let available = if start == 0 {
            width
        } else {
            width - indent_width
        };
        let probe_end = ends
            .get(first + WORD_PROBE - 1)
            .copied()
            .unwrap_or(text.len());
        let mut fits = |end: usize, limit: Option<usize>| {
            if limit.is_some_and(|limit| end > limit) {
                return None;
            }
            Some(measure(start..end) <= available)
        };
        let from = words.partition_point(|&at| at <= start || (start == 0 && at <= indent));
        let words = &words[from..];
        let end = match fitting_count(words.len(), |i| fits(words[i], Some(probe_end))) {
            Some(n) if n > 0 => words[n - 1],
            _ => {
                // Shaped graphemes always fit their own row: at least one goes on each.
                let n =
                    fitting_count(ends.len() - first, |i| fits(ends[first + i], None)).unwrap_or(0);
                let fitting = ends[first + n.max(1) - 1];
                if fitting == text.len() {
                    break;
                }
                let n = words.partition_point(|&at| at <= fitting);
                n.checked_sub(1).map_or(fitting, |n| words[n])
            }
        };
        if end == text.len() {
            break;
        }
        rows.push(start..end);
        first = ends.partition_point(|&at| at <= end);
        start = end;
    }
    rows.push(start..text.len());
    Wrapped { rows, indent }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::px;

    /// Every character 10 px wide.
    fn rows(text: &str, width: f32) -> Vec<&str> {
        let w = wrap(text, px(width), &[], |r| {
            px(10. * text[r].chars().count() as f32)
        });
        w.rows.iter().map(|r| &text[r.clone()]).collect()
    }

    #[test]
    fn breaks_after_the_space_that_ends_a_word() {
        assert_eq!(rows("alpha beta gamma", 110.), ["alpha beta ", "gamma"]);
        assert_eq!(rows("alpha beta gamma", 1000.), ["alpha beta gamma"]);
        assert_eq!(rows("", 100.), [""]);
    }

    #[test]
    fn a_word_wider_than_the_row_breaks_between_characters() {
        assert_eq!(rows("x wwwwwwwwww y", 50.), ["x ", "wwwww", "wwwww", " y"]);
    }

    #[test]
    fn continuation_rows_are_indented_by_the_leading_spaces() {
        let text = "  ab cd ef";
        let w = wrap(text, px(60.), &[], |r| {
            px(10. * text[r].chars().count() as f32)
        });
        assert_eq!(w.indent, 2);
        let rows: Vec<_> = w.rows.iter().map(|r| &text[r.clone()]).collect();
        // The first row has the full 60 px, the rest 60 - 20.
        assert_eq!(rows, ["  ab ", "cd ", "ef"]);
    }

    #[test]
    fn a_row_never_breaks_inside_a_token() {
        let text = "ab @x/y/z cd";
        let w = wrap(text, px(60.), std::slice::from_ref(&(3..9)), |r| {
            px(10. * text[r].chars().count() as f32)
        });
        let rows: Vec<_> = w.rows.iter().map(|r| &text[r.clone()]).collect();
        assert_eq!(rows, ["ab ", "@x/y/z", " cd"]);
    }

    #[test]
    fn a_hyphen_is_a_break_opportunity() {
        assert_eq!(rows("well-known", 60.), ["well-", "known"]);
    }
}
