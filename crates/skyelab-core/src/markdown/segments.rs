//! Where each rendered piece came from in the source.

use std::collections::BTreeMap;
use std::ops::Range;

/// A piece of rendered text and the source it was drawn from. A `linear` piece maps byte for byte; any other (an
/// entity, an escape) maps only as a whole.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Segment {
    pub rendered: Range<usize>,
    pub source: Range<usize>,
    pub linear: bool,
}

/// The segments of a text node's `rendered` text, whose node spans `span` (document offsets) in `src`, which starts
/// at `offset`. The text of an escaped character starts after its backslash, so with `escape` a backslash right
/// before the span joins the first character's segment.
pub(super) fn text_segments(
    src: &str,
    rendered: &str,
    span: Option<Range<usize>>,
    offset: usize,
    escape: bool,
) -> Vec<Segment> {
    let Some(span) = span else { return Vec::new() };
    let local = span.start.saturating_sub(offset)..span.end.saturating_sub(offset);
    let Some(raw) = src.get(local.clone()) else {
        return Vec::new();
    };
    let mut segments = aligned(raw, rendered, span.start, true, true);
    if escape
        && let Some(previous) = local.start.checked_sub(1)
        && src.as_bytes().get(previous) == Some(&b'\\')
        && let Some(first) = segments.first_mut()
    {
        let first_len = rendered[first.rendered.start..]
            .chars()
            .next()
            .map_or(0, char::len_utf8);
        if first.linear && first.rendered.len() > first_len {
            let rest = Segment {
                rendered: first.rendered.start + first_len..first.rendered.end,
                source: first.source.start + first_len..first.source.end,
                linear: true,
            };
            first.rendered.end = rest.rendered.start;
            first.source.end = rest.source.start;
            segments.insert(1, rest);
        }
        let first = &mut segments[0];
        first.source.start -= 1;
        first.linear = false;
    }
    segments
}

/// The segments of a code block's or inline code's `code`, whose node spans `span`: a fence's opening line and
/// closing fence render nothing.
pub(super) fn code_segments(
    src: &str,
    code: &str,
    span: Option<Range<usize>>,
    offset: usize,
) -> Vec<Segment> {
    let Some(span) = span else { return Vec::new() };
    let Some(raw) = src.get(span.start.saturating_sub(offset)..span.end.saturating_sub(offset))
    else {
        return Vec::new();
    };
    let trimmed = raw.trim_start();
    let fence = trimmed
        .chars()
        .next()
        .filter(|c| matches!(c, '`' | '~'))
        .map(|c| (c, trimmed.chars().take_while(|x| *x == c).count()))
        .filter(|(_, n)| *n >= 3);
    let body = match fence {
        Some((fence, n)) => {
            let start = raw.find('\n').map_or(raw.len(), |i| i + 1);
            let last_line = raw.rfind('\n').map_or(start, |i| i + 1);
            let closing = raw[last_line..].trim();
            let closed = closing.chars().count() >= n && closing.chars().all(|c| c == fence);
            start..if closed { last_line } else { raw.len() }
        }
        None => 0..raw.len(),
    };
    aligned(
        &raw[body.clone()],
        code,
        span.start + body.start,
        false,
        false,
    )
}

/// Walks `rendered` against its source `raw` (at `base` in the document), pairing each rendered character with
/// the source it came from: itself, an escape, an entity, or a line ending a space stands for.
fn aligned(raw: &str, rendered: &str, base: usize, entities: bool, escapes: bool) -> Vec<Segment> {
    let mut segments = Vec::new();
    let mut cursor = 0;
    let mut at = 0;
    let mut white_end = 0;
    let mut index: Option<BTreeMap<char, Vec<usize>>> = None;
    let mut entity_at = None;
    let mut entity = None;
    // Only the final LF may take in source-only text before it.
    let final_line_start = raw
        .strip_suffix('\n')
        .and_then(|p| p.rfind('\n'))
        .map_or(0, |i| i + 1);

    while at < rendered.len() {
        if entities && entity_at != Some(cursor) {
            entity = decoded_entity(&raw[cursor..]);
            entity_at = Some(cursor);
        }
        if let Some((decoded, len)) = &entity
            && rendered[at..].starts_with(decoded.as_str())
        {
            let end = at + decoded.len();
            push(
                &mut segments,
                Segment {
                    rendered: at..end,
                    source: base + cursor..base + cursor + len,
                    linear: false,
                },
            );
            at = end;
            cursor += len;
            continue;
        }
        let ch = rendered[at..].chars().next().unwrap_or_default();
        let end = at + ch.len_utf8();
        let rest = &raw[cursor..];
        if ch == ' ' && cursor >= white_end {
            white_end = cursor
                + rest
                    .bytes()
                    .position(|b| !matches!(b, b' ' | b'\t'))
                    .unwrap_or(rest.len());
        }
        let (skip, len) =
            if ch == ' ' && matches!(raw.as_bytes().get(white_end), Some(b'\n' | b'\r')) {
                (
                    white_end - cursor,
                    if raw[white_end..].starts_with("\r\n") {
                        2
                    } else {
                        1
                    },
                )
            } else if ch == '\n' && rest.ends_with('\n') && cursor >= final_line_start {
                (0, rest.len())
            } else if escapes
                && let Some(escaped) = rest.strip_prefix('\\')
                && escaped.starts_with(ch)
            {
                (0, 1 + ch.len_utf8())
            } else if rest.starts_with(ch) {
                (0, ch.len_utf8())
            } else if let Some(found) = find_char(raw, cursor, ch, &mut index) {
                (found - cursor, ch.len_utf8())
            } else {
                // Source-only syntax with no exact mapping: leave a gap and keep aligning.
                at = end;
                continue;
            };
        let start = cursor + skip;
        push(
            &mut segments,
            Segment {
                rendered: at..end,
                source: base + start..base + start + len,
                linear: len == ch.len_utf8(),
            },
        );
        cursor = start + len;
        at = end;
    }
    segments
}

/// The first `ch` at or after `cursor`. After the first miss the rest of `raw` is indexed once, so a run of misses
/// doesn't rescan it each time.
fn find_char(
    raw: &str,
    cursor: usize,
    ch: char,
    index: &mut Option<BTreeMap<char, Vec<usize>>>,
) -> Option<usize> {
    if let Some(index) = index.as_ref() {
        let offsets = index.get(&ch)?;
        return offsets
            .get(offsets.partition_point(|&o| o < cursor))
            .copied();
    }
    if let Some(i) = raw[cursor..].find(ch) {
        return Some(cursor + i);
    }
    let mut built = BTreeMap::<char, Vec<usize>>::new();
    for (i, c) in raw[cursor..].char_indices() {
        built.entry(c).or_default().push(cursor + i);
    }
    *index = Some(built);
    None
}

/// Pushes `segment`, joining it to the previous one when both are linear and adjacent.
fn push(segments: &mut Vec<Segment>, segment: Segment) {
    if let Some(previous) = segments.last_mut()
        && previous.linear
        && segment.linear
        && previous.rendered.end == segment.rendered.start
        && previous.source.end == segment.source.start
    {
        previous.rendered.end = segment.rendered.end;
        previous.source.end = segment.source.end;
    } else {
        segments.push(segment);
    }
}

/// The character reference at the start of `s` (`&amp;`, `&#169;`, `&#x1F600;`): what it decodes to and its
/// length in `s`.
fn decoded_entity(s: &str) -> Option<(String, usize)> {
    let candidate = s.strip_prefix('&')?;
    let end = candidate
        .bytes()
        .position(|b| b == b';' || !(b.is_ascii_alphanumeric() || b == b'#'))?;
    if candidate.as_bytes()[end] != b';' {
        return None;
    }
    let name = &candidate[..end];
    let decoded = if let Some(hex) = name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")) {
        char::from_u32(u32::from_str_radix(hex, 16).ok()?)?.to_string()
    } else if let Some(dec) = name.strip_prefix('#') {
        char::from_u32(dec.parse().ok()?)?.to_string()
    } else {
        named_entity(&s[..end + 2])?
    };
    Some((decoded, end + 2))
}

/// A named reference (`&copy;`), decoded by the parser itself: the text of a paragraph holding only it.
fn named_entity(reference: &str) -> Option<String> {
    let root = super::blocks::to_mdast(reference, &markdown::ParseOptions::default())?;
    let text = match root.children()?.first()?.children()?.as_slice() {
        [markdown::mdast::Node::Text(t)] => t.value.clone(),
        _ => return None,
    };
    (text != reference).then_some(text)
}
