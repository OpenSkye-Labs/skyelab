//! Streaming rows: a long streaming reply is split into rows of whole markdown blocks while it grows, and joined
//! again when it settles.

use super::{DeltaKind, Item, Items};

/// Settles rows still streaming: a block that never completed (the turn failed or was stopped) stays as it
/// streamed, its split parts (see [`split_live`]) joined again; one that streamed only blanks goes. Returns the
/// first row that changed.
pub fn settle_live(items: &mut Items) -> Option<usize> {
    let mut first = None;
    // Rows before the last turn divider were settled when that turn ended; a replayed thread ends hundreds of turns.
    let mut ix = items
        .iter()
        .rposition(|i| matches!(i, Item::Done { .. }))
        .map_or(0, |d| d + 1);
    while ix < items.len() {
        if let Item::Live { kind, .. } = items[ix] {
            let end = live_run_end(items, ix, kind);
            let text = live_text(items, ix..end);
            first = first.or(Some(ix));
            if text.trim().is_empty() {
                items.remove(ix..end);
                continue;
            }
            items.remove(ix + 1..end);
            items[ix] = settled(kind, text, ix);
        }
        ix += 1;
    }
    first
}

/// A streaming text row is split once it grows past this many bytes: its whole markdown blocks go into a row of
/// their own, so each delta lays out only the growing tail (and the rows on screen), not the whole reply.
const LIVE_SPLIT: usize = 2048;

/// Splits streaming text row `ix` (the growing tail) after its last whole markdown block, once it is longer than
/// [`LIVE_SPLIT`]: the blocks stay in row `ix`, the rest goes on streaming in a new row after it. The parts are
/// consecutive `Live` rows of one kind, joined again by `finish` and [`settle_live`].
pub(super) fn split_live(items: &mut Items, ix: usize) {
    let Item::Live {
        kind: DeltaKind::Text,
        text,
    } = &mut items[ix]
    else {
        return;
    };
    if text.len() <= LIVE_SPLIT {
        return;
    }
    let Some(cut) = block_cut(text).filter(|c| *c >= LIVE_SPLIT / 2) else {
        return;
    };
    let tail = text.split_off(cut);
    items.insert(
        ix + 1,
        Item::Live {
            kind: DeltaKind::Text,
            text: tail,
        },
    );
}

/// Where `text` can be cut so the part before holds only whole markdown blocks: just after its last blank line that
/// is outside a code fence and followed by a line that starts flush left (an indented one may continue a list item
/// or be indented code). `None` when there is no such line yet.
fn block_cut(text: &str) -> Option<usize> {
    let mut fence: Option<(char, usize)> = None;
    let mut blank_end = None; // the end of the last blank line seen outside a fence
    let mut cut = None;
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let start = at;
        at += line.len();
        let body = line.trim_start_matches(' ');
        let marker = body.chars().next().filter(|c| *c == '`' || *c == '~');
        let run = marker.map_or(0, |m| body.chars().take_while(|c| *c == m).count());
        match (fence, marker) {
            (Some((m, n)), Some(c)) if c == m && run >= n && body[run..].trim().is_empty() => {
                fence = None;
                continue;
            }
            (Some(_), _) => continue,
            (None, Some(c)) if run >= 3 && line.len() - body.len() < 4 => {
                // An indented fence may sit inside a list item, like an indented line.
                if blank_end == Some(start) && line.len() == body.len() {
                    cut = Some(start);
                }
                fence = Some((c, run));
                continue;
            }
            _ => {}
        }
        if line.trim().is_empty() {
            if line.ends_with('\n') {
                blank_end = Some(at);
            }
        } else if blank_end == Some(start) && !line.starts_with([' ', '\t']) {
            cut = Some(start);
        }
    }
    cut
}

/// The end of the run of consecutive `Live` rows of `kind` that starts at `start`.
fn live_run_end(items: &[Item], start: usize, kind: DeltaKind) -> usize {
    start
        + items[start..]
            .iter()
            .take_while(|i| matches!(i, Item::Live { kind: k, .. } if *k == kind))
            .count()
}

/// The first row of the run of `Live` rows of `kind` that ends at `last`.
pub(super) fn live_run_start(items: &[Item], last: usize, kind: DeltaKind) -> usize {
    last - items[..last]
        .iter()
        .rev()
        .take_while(|i| matches!(i, Item::Live { kind: k, .. } if *k == kind))
        .count()
}

/// The text of `Live` rows `range`, joined: one streamed block, as it streamed.
pub(super) fn live_text(items: &[Item], range: std::ops::Range<usize>) -> String {
    items[range]
        .iter()
        .filter_map(|i| match i {
            Item::Live { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// How many rows the streaming text block was split into beyond one, so a row id counted from the row count (a
/// stderr row's) is the one it gets when the thread is read back, unsplit.
pub(super) fn split_extra(items: &[Item]) -> usize {
    items
        .iter()
        .rev()
        .take_while(|i| matches!(i, Item::Live { .. } | Item::Prompt(_) | Item::Steer(_)))
        .filter(|i| {
            matches!(
                i,
                Item::Live {
                    kind: DeltaKind::Text,
                    ..
                }
            )
        })
        .count()
        .saturating_sub(1)
}

/// A complete text or thinking row at `ix`.
pub(super) fn settled(kind: DeltaKind, text: String, ix: usize) -> Item {
    match kind {
        DeltaKind::Text => Item::Text(text),
        DeltaKind::Thinking => Item::Thinking {
            id: format!("thinking-{ix}"),
            text,
        },
    }
}

/// A complete text or thinking block: it replaces its streaming row (returned as changed), or is pushed. An empty
/// one (thinking the agent didn't show) keeps what streamed, or adds nothing; when only blanks streamed, the
/// streaming row goes too.
pub(super) fn finish(items: &mut Items, kind: DeltaKind, text: &str) -> Option<usize> {
    // The streaming row and the parts split off before it (`split_live`) become the one complete row.
    let at = super::live(items, kind).map(|last| live_run_start(items, last, kind)..last + 1);
    let text = match (text.trim().is_empty(), &at) {
        (false, _) => text.to_owned(),
        (true, Some(run)) => live_text(items, run.clone()),
        (true, None) => return None,
    };
    if let (true, Some(run)) = (text.trim().is_empty(), &at) {
        items.remove(run.clone());
        return Some(run.start);
    }
    match at {
        Some(run) => {
            let ix = run.start;
            items.remove(ix + 1..run.end);
            items[ix] = settled(kind, text, ix);
            Some(ix)
        }
        None => {
            items.push(settled(kind, text, items.len()));
            None
        }
    }
}
