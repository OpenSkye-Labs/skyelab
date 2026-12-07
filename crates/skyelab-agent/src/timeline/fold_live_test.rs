//! The running turn's live fold, and failed or stopped turns folding like finished ones (#331).

use super::*;
use crate::timeline::{Items, Record, ToolItem, apply};
use crate::{Block, DeltaKind, Event};

fn tool(id: &str) -> Item {
    Item::Tool(ToolItem {
        id: id.into(),
        name: "Bash".into(),
        input: "{}".into(),
        raw: serde_json::json!({}),
        result: Some("ok".into()),
        is_error: false,
        edit_start: None,
    })
}

fn done(is_error: bool) -> Item {
    Item::Done {
        is_error,
        duration_ms: 1000,
        cost_usd: 0.0,
        total_usd: 0.0,
        usage: None,
        at_ms: None,
        error: is_error.then(|| "interrupted".into()),
        copied: false,
    }
}

fn running() -> Items {
    [
        Item::Prompt("first".into()),
        tool("old"),
        Item::Text("old reply".into()),
        done(false),
        Item::Prompt("go".into()),
        Item::Thinking {
            id: "t".into(),
            text: "hmm".into(),
        },
        tool("a"),
        Item::Text("between".into()),
        tool("b"),
    ]
    .into_iter()
    .collect()
}

#[test]
fn a_running_turn_folds_its_work_into_one_live_row() {
    let items = running();
    // The last text stays out while it is the newest; the work around it folds.
    assert_eq!(fold_of(&items, 5, true), Some(Fold::Live));
    assert_eq!(fold_of(&items, 6, true), Some(Fold::Live));
    assert_eq!(fold_of(&items, 7, true), None, "the newest text stays");
    assert_eq!(fold_of(&items, 8, true), Some(Fold::Live));
    assert_eq!(head(&items, Fold::Live), Some(5));
    assert_eq!(
        live_latest(&items),
        Some(8),
        "the live row names the latest call"
    );
    assert_eq!(folded_rows(&items, Fold::Live), vec![5, 6, 8]);
    // Not running: nothing says the trailing turn ended, so nothing folds.
    assert_eq!(fold_of(&items, 6, false), None);
    // The earlier finished turn keeps its own fold.
    assert_eq!(fold_of(&items, 1, true), Some(Fold::Done(3)));
}

#[test]
fn the_live_key_is_stable_through_the_turn_and_opens_its_rows() {
    let mut items = running();
    let key = fold_key_of(&items, Fold::Live);
    assert!(key.starts_with("live:"));
    items.push(Item::Text("newer".into()));
    assert_eq!(fold_key_of(&items, Fold::Live), key, "same turn, same key");
    assert_eq!(rows_of(&items, &key), Some(5..10));
    // The older text folds once a newer one comes, and the head stays on the turn's first work row.
    assert_eq!(fold_of(&items, 7, true), Some(Fold::Live));
    assert_eq!(head(&items, Fold::Live), Some(5));
}

#[test]
fn a_streaming_thinking_row_folds_and_streaming_text_stays() {
    let mut items = running();
    items.push(Item::Live {
        kind: DeltaKind::Thinking,
        text: "so".into(),
    });
    assert_eq!(fold_of(&items, 9, true), Some(Fold::Live));
    items.push(Item::Live {
        kind: DeltaKind::Text,
        text: "Here".into(),
    });
    assert_eq!(fold_of(&items, 10, true), None);
}

#[test]
fn a_failed_or_stopped_turn_folds_like_a_finished_one() {
    let items: Items = [
        Item::Prompt("go".into()),
        tool("a"),
        Item::Text("half".into()),
        done(true),
    ]
    .into_iter()
    .collect();
    assert_eq!(folded_by(&items, 1), Some(3));
    assert_eq!(fold_head(&items, 3), Some(1));
    assert_eq!(folded_by(&items, 2), None, "its last text stays");
}

#[test]
fn a_text_folding_mid_turn_is_remeasured() {
    let mut items = running();
    let changed = apply(
        &mut items,
        &Record::Agent(Event::Assistant {
            content: vec![Block::Text {
                text: "next".into(),
            }],
        }),
    );
    // Row 7 ("between") folds now that a newer text came: the list must measure it again.
    assert!(changed.is_some_and(|c| c <= 7), "changed from {changed:?}");
}

#[test]
fn output_after_a_finished_turn_is_no_live_row() {
    let items: Items = [
        Item::Prompt("go".into()),
        Item::Text("done".into()),
        done(false),
        Item::Output {
            id: "output-3".into(),
            text: "mcp warning".into(),
        },
    ]
    .into_iter()
    .collect();
    // An idle agent's stderr: the view passes running for any live session.
    assert_eq!(fold_of(&items, 3, true), None);
    assert_eq!(head(&items, Fold::Live), None);
}
