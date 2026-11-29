//! The selection's geometry, with no window: a selection is the band of rows between two window points (anchor and
//! cursor), and a text's selected range is every character whose middle falls inside that band. These are the rules
//! gpui-base 0.11's window selection uses, so a selection reads the same on both engines while both are in use.

use gpui::{Bounds, Pixels, Point, TextLayout};
use std::ops::Range;

/// The byte range of `text` (laid out as `layout`) that the band from `start` to `end` covers.
pub(super) fn range_in(
    text: &str,
    layout: &TextLayout,
    start: Point<Pixels>,
    end: Point<Pixels>,
) -> Option<Range<usize>> {
    if text.is_empty() || text.len() != layout.len() {
        return None;
    }
    let line_height = layout.line_height();
    let (rows_top, rows_bottom) = rows_extent(layout, line_height);
    let (top, bottom) = (start.y.min(end.y), start.y.max(end.y));
    if rows_bottom <= top || rows_top > bottom {
        return None;
    }
    if top < rows_top && bottom >= rows_bottom {
        return Some(0..text.len());
    }
    let mut range: Option<Range<usize>> = None;
    for (offset, character) in text.char_indices() {
        let next = offset + character.len_utf8();
        let Some(position) = layout.position_for_index(offset) else {
            continue;
        };
        let width = layout
            .position_for_index(next)
            .filter(|n| n.y == position.y)
            .map_or_else(|| line_height / 2., |n| n.x - position.x);
        if in_band(position, width, start, end, line_height) {
            range.get_or_insert(offset..offset).end = next;
        }
    }
    range
}

fn in_band(
    position: Point<Pixels>,
    width: Pixels,
    start: Point<Pixels>,
    end: Point<Pixels>,
    line_height: Pixels,
) -> bool {
    let on_row = |p: Point<Pixels>| p.y >= position.y && p.y < position.y + line_height;
    let (top, bottom) = (start.y.min(end.y), start.y.max(end.y));
    let x = position.x + width / 2.;
    if position.y + line_height <= top || position.y > bottom {
        return false;
    }
    if on_row(start) && on_row(end) {
        return x >= start.x.min(end.x) && x <= start.x.max(end.x);
    }
    let (upper, lower) = if start.y < end.y {
        (start, end)
    } else {
        (end, start)
    };
    if on_row(upper) {
        x >= upper.x
    } else if on_row(lower) {
        x <= lower.x
    } else {
        true
    }
}

/// The top of the first laid-out row and the bottom of the last, summed the way `position_for_index` places rows.
fn rows_extent(layout: &TextLayout, line_height: Pixels) -> (Pixels, Pixels) {
    let top = layout.bounds().top();
    let row = layout.line_height();
    let lines = layout.line_layouts();
    let mut last_top = top;
    for line in lines.iter().take(lines.len().saturating_sub(1)) {
        last_top += line.size(row).height;
    }
    let last_row = lines.last().map_or(top, |line| {
        last_top + line.wrap_boundaries.len() as f32 * row
    });
    (top, last_row + line_height)
}

/// The quads that highlight `range` of `layout`: the first row from its start, whole rows between, the last to its end.
pub(super) fn quads(layout: &TextLayout, range: Range<usize>) -> Vec<Bounds<Pixels>> {
    let (Some(start), Some(end)) = (
        layout.position_for_index(range.start),
        layout.position_for_index(range.end),
    ) else {
        return Vec::new();
    };
    let (bounds, line_height) = (layout.bounds(), layout.line_height());
    if start.y == end.y {
        return vec![Bounds::from_corners(
            start,
            Point::new(end.x, end.y + line_height),
        )];
    }
    let mut out = vec![Bounds::from_corners(
        start,
        Point::new(bounds.right(), start.y + line_height),
    )];
    if end.y > start.y + line_height {
        out.push(Bounds::from_corners(
            Point::new(bounds.left(), start.y + line_height),
            Point::new(bounds.right(), end.y),
        ));
    }
    out.push(Bounds::from_corners(
        Point::new(bounds.left(), end.y),
        Point::new(end.x, end.y + line_height),
    ));
    out
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Word,
    Space,
    Newline,
    Other,
}

fn kind(c: char) -> Kind {
    if c == '_'
        || c.is_ascii_alphanumeric()
        || matches!(c, '\u{00C0}'..='\u{024F}' | '\u{0400}'..='\u{04FF}' | '\u{1E00}'..='\u{1EFF}' | '\u{0300}'..='\u{036F}')
    {
        Kind::Word
    } else if matches!(c, '\n' | '\r') {
        Kind::Newline
    } else if c.is_whitespace() {
        Kind::Space
    } else {
        Kind::Other
    }
}

/// What a double click at byte `offset` selects: a run of word characters or of spaces, else the one character.
pub(super) fn word_at(text: &str, offset: usize) -> Option<Range<usize>> {
    let offset = floor_char(text, offset);
    let c = text[offset..].chars().next()?;
    let k = kind(c);
    let joins = |n: char| k == kind(n) && matches!(k, Kind::Word | Kind::Space);
    let start = text[..offset]
        .chars()
        .rev()
        .take(128)
        .take_while(|n| joins(*n))
        .fold(offset, |o, n| o - n.len_utf8());
    let end = text[offset + c.len_utf8()..]
        .chars()
        .take(128)
        .take_while(|n| joins(*n))
        .fold(offset + c.len_utf8(), |o, n| o + n.len_utf8());
    Some(start..end)
}

/// What a triple click at byte `offset` selects: its logical line, without the newline.
pub(super) fn line_at(text: &str, offset: usize) -> Range<usize> {
    let offset = floor_char(text, offset);
    let start = text[..offset].rfind('\n').map_or(0, |n| n + 1);
    let end = text[offset..].find('\n').map_or(text.len(), |n| offset + n);
    start..end
}

fn floor_char(text: &str, offset: usize) -> usize {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

#[cfg(test)]
mod tests {
    use super::{line_at, word_at};

    #[test]
    fn a_word_joins_word_characters_and_underscores_only() {
        let text = "Alpha beta_gamma, delta.";
        assert_eq!(&text[word_at(text, 8).expect("a word")], "beta_gamma");
        assert_eq!(&text[word_at(text, 16).expect("a comma")], ",");
        assert_eq!(&text[word_at(text, 5).expect("a space")], " ");
        assert_eq!(word_at(text, text.len()), None);
        assert_eq!(
            &"héllo wörld"[word_at("héllo wörld", 2).expect("mid char")],
            "héllo"
        );
    }

    #[test]
    fn a_line_stops_at_newlines() {
        let text = "one\ntwo three\nfour";
        assert_eq!(&text[line_at(text, 6)], "two three");
        assert_eq!(&text[line_at(text, 0)], "one");
        assert_eq!(&text[line_at(text, text.len())], "four");
    }
}
