//! A finished turn's fold, T3's and Synara's "Worked for 4m 20s ›": the turn's work rows (tools, thinking, output,
//! todos, the text between them) fold behind one header drawn above the first of them. The final reply, questions,
//! approvals and notes stay. A turn that ends in an error result (failed, or stopped with Stop) folds the same way. A
//! running turn folds its work into one live row (T3's `work-live`) that names its latest row; a turn with no result
//! that no longer runs (crashed) never folds, as nothing says it ended. These are the rules; each app draws the header.

use super::{Item, Items};
use crate::DeltaKind;
use std::ops::Range;

/// Which fold hides a row: the finished turn whose divider is the row given, or the running turn's live row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fold {
    Done(usize),
    Live,
}

/// The fold that hides row `ix`, if any; `running` says the trailing turn is still running.
pub fn fold_of(items: &[Item], ix: usize, running: bool) -> Option<Fold> {
    folded_by(items, ix).map(Fold::Done).or_else(|| {
        let live = live_turn(items).filter(|_| running)?;
        live.folds(items, ix).then_some(Fold::Live)
    })
}

/// The row a fold's header (or live row) is drawn above.
pub fn head(items: &[Item], fold: Fold) -> Option<usize> {
    match fold {
        Fold::Done(done) => fold_head(items, done),
        Fold::Live => live_turn(items)?.rows(items).next(),
    }
}

/// The rows a fold hides, in order: what its opened box shows.
pub fn folded_rows(items: &[Item], fold: Fold) -> Vec<usize> {
    match fold {
        Fold::Done(done) => {
            let start = turn_start(items, done);
            let reply = reply(items, start, done);
            (start..done)
                .filter(|&j| work(&items[j]) && Some(j) != reply)
                .collect()
        }
        Fold::Live => live_turn(items).map_or_else(Vec::new, |l| l.rows(items).collect()),
    }
}

/// The expanded-set key of a fold. The live one is keyed by its turn's prompt row, so it stays put through the turn.
pub fn fold_key_of(items: &Items, fold: Fold) -> String {
    match fold {
        Fold::Done(done) => fold_key(items, done),
        Fold::Live => {
            let start = turn_start(items, items.len());
            let prompt = start.checked_sub(1).map_or(0, |p| items.key(p));
            format!("live:{prompt}")
        }
    }
}

/// The newest row the running turn's live row hides: the row it names.
pub fn live_latest(items: &[Item]) -> Option<usize> {
    live_turn(items)?.rows(items).next_back()
}

/// The trailing turn a live row can fold: the rows after the last prompt, worked out once per call.
struct LiveTurn {
    start: usize,
    /// Its newest text, which may be the reply: it stays out.
    reply: Option<usize>,
}

/// The trailing turn, when a prompt opened it. Rows after a divider (an idle agent's stderr) are no running turn.
fn live_turn(items: &[Item]) -> Option<LiveTurn> {
    let start = turn_start(items, items.len());
    let prompted = matches!(
        start.checked_sub(1).map(|p| &items[p]),
        Some(Item::Prompt(_))
    );
    prompted.then(|| LiveTurn {
        start,
        reply: reply(items, start, items.len()),
    })
}

impl LiveTurn {
    /// Whether row `ix` folds into the live row: its work, streaming thinking too, but not its newest text.
    fn folds(&self, items: &[Item], ix: usize) -> bool {
        let Some(item) = items.get(ix).filter(|_| ix >= self.start) else {
            return false;
        };
        let thinking = matches!(
            item,
            Item::Live {
                kind: DeltaKind::Thinking,
                ..
            }
        );
        (thinking || work(item)) && self.reply != Some(ix)
    }

    fn rows<'a>(&'a self, items: &'a [Item]) -> impl DoubleEndedIterator<Item = usize> + 'a {
        (self.start..items.len()).filter(move |&j| self.folds(items, j))
    }
}

/// The running turn's live head and its newest text: when either moves, rows between change height.
pub fn live_bounds(items: &[Item]) -> (Option<usize>, Option<usize>) {
    live_turn(items).map_or((None, None), |l| (l.rows(items).next(), l.reply))
}

/// The expanded-set key of the turn whose divider is row `done`, by the divider's row key so it stays with the turn
/// when rows go in above it. No agent id has this shape.
pub fn fold_key(items: &Items, done: usize) -> String {
    format!("fold:{}", items.key(done))
}

/// The expanded-set key of the changed-files card under the divider at row `done`, by its row key like `fold_key`.
pub fn files_key(items: &Items, done: usize) -> String {
    format!("files:{}", items.key(done))
}

/// The rows a key's toggle changes: a turn's whole fold, or the one row that expands.
pub fn rows_of(items: &Items, key: &str) -> Option<Range<usize>> {
    let row = |k: &str| k.parse().ok().and_then(|k| items.position(k));
    // A divider's files card and a long prompt's fold each change their own row.
    if let Some(one) = key.strip_prefix("files:").or(key.strip_prefix("prompt:")) {
        return row(one).map(|ix| ix..ix + 1);
    }
    if let Some(prompt) = key.strip_prefix("live:") {
        let start = match prompt {
            "0" => 0,
            p => row(p)? + 1,
        };
        return Some(start..items.len());
    }
    match key.strip_prefix("fold:").and_then(row) {
        Some(done) => Some(turn_start(items, done)..done + 1),
        None => items
            .iter()
            .position(|i| i.expand_id() == Some(key))
            .map(|ix| ix..ix + 1),
    }
}

/// Where the fold of the turn ending at row `done` starts: after the last prompt or divider before it. A turn that was
/// stopped or crashed has no divider, so its rows end at the next prompt and never fold into the turn after it. A
/// steered message is part of the turn, so the fold reaches past it.
pub fn turn_start(items: &[Item], done: usize) -> usize {
    items[..done]
        .iter()
        .rposition(|i| matches!(i, Item::Done { .. } | Item::Prompt(_)))
        .map_or(0, |p| p + 1)
}

/// The rows a fold can hide.
fn work(item: &Item) -> bool {
    match item {
        // A visual reply stays out, above the reply, as T3 shows it; a plan call is drawn by its plan card, which stays.
        Item::Tool(t) => !crate::mcp::is_rendered_page(t) && t.name != crate::PLAN_TOOL,
        Item::Subagent(_)
        | Item::Thinking { .. }
        | Item::Output { .. }
        | Item::Todo(_)
        | Item::Text(_) => true,
        _ => false,
    }
}

/// The turn's reply: its last text, which the fold never hides.
fn reply(items: &[Item], start: usize, done: usize) -> Option<usize> {
    items[start..done]
        .iter()
        .rposition(|i| matches!(i, Item::Text(_)))
        .map(|r| start + r)
}

/// The finished turn's divider row that folds row `ix`, if one does.
// shortcut: walks the turn on each drawn row (only visible rows are drawn); cache the folds per turn if very long
// turns ever scroll slowly.
pub fn folded_by(items: &[Item], ix: usize) -> Option<usize> {
    if !work(items.get(ix)?) {
        return None;
    }
    let done = ix
        + 1
        + items[ix + 1..]
            .iter()
            .position(|i| matches!(i, Item::Done { .. }))?;
    let start = turn_start(items, done);
    (ix >= start && reply(items, start, done) != Some(ix)).then_some(done)
}

/// The first row the turn ending at `done` folds: its header is drawn above it. `None` when nothing folds.
pub fn fold_head(items: &[Item], done: usize) -> Option<usize> {
    let Some(Item::Done { .. }) = items.get(done) else {
        return None;
    };
    let start = turn_start(items, done);
    let reply = reply(items, start, done);
    (start..done).find(|&j| work(&items[j]) && Some(j) != reply)
}

/// The divider of the finished turn whose reply is row `ix`, if it is one: its actions row shows the turn's time.
pub fn reply_of(items: &[Item], ix: usize) -> Option<usize> {
    if !matches!(items.get(ix)?, Item::Text(_)) {
        return None;
    }
    for (j, item) in items.iter().enumerate().skip(ix + 1) {
        match item {
            Item::Done { .. } => return Some(j),
            Item::Text(_) | Item::Live { .. } => return None,
            _ => {}
        }
    }
    None
}

#[cfg(test)]
#[path = "fold_live_test.rs"]
mod tests;
