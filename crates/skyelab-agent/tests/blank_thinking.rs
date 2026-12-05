//! #289.3: thinking the agent didn't show (an empty block, or only whitespace streamed) leaves no "Thought" row, live
//! or settled, so a turn never stacks empty ones.

use skyelab_agent::timeline::{Item, Items, Record, apply, settle_live};
use skyelab_agent::{Block, DeltaKind, Event};

fn thinking(t: &str) -> Record {
    Record::Agent(Event::Assistant {
        content: vec![Block::Thinking { thinking: t.into() }],
    })
}

fn delta(t: &str) -> Record {
    Record::Agent(Event::Delta {
        kind: DeltaKind::Thinking,
        text: t.into(),
    })
}

fn thoughts(records: &[Record]) -> Vec<String> {
    let mut items = Items::default();
    for r in records {
        apply(&mut items, r);
    }
    settle_live(&mut items);
    items
        .iter()
        .filter_map(|i| match i {
            Item::Thinking { text, .. } => Some(text.clone()),
            Item::Live {
                kind: DeltaKind::Thinking,
                text,
            } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn an_empty_thinking_block_adds_no_row() {
    let got = thoughts(&[Record::Prompt("go".into()), thinking(""), thinking("  \n")]);
    assert!(got.is_empty(), "{got:?}");
}

#[test]
fn an_empty_delta_starts_no_row() {
    let mut items = Items::default();
    apply(&mut items, &Record::Prompt("go".into()));
    assert_eq!(apply(&mut items, &delta("")), None, "nothing changed");
    assert_eq!(items.len(), 1);
}

#[test]
fn whitespace_that_streamed_settles_to_nothing() {
    // The block ends empty: what streamed was only blank.
    let got = thoughts(&[Record::Prompt("go".into()), delta("\n\n"), thinking("")]);
    assert!(got.is_empty(), "{got:?}");
    // The turn ends (stopped) with only blank thinking streamed.
    let got = thoughts(&[Record::Prompt("go".into()), delta(" ")]);
    assert!(got.is_empty(), "{got:?}");
}

#[test]
fn real_thinking_still_shows() {
    let got = thoughts(&[
        Record::Prompt("go".into()),
        delta("Read"),
        delta(" it"),
        thinking(""),
    ]);
    assert_eq!(got, vec!["Read it".to_owned()]);
}

#[test]
fn a_stop_during_blank_thinking_leaves_the_finished_text_unmarked() {
    let mut items = Items::default();
    for r in [
        Record::Prompt("go".into()),
        Record::Agent(Event::Assistant {
            content: vec![Block::Text {
                text: "Done reading.".into(),
            }],
        }),
        delta(" "),
        Record::Agent(Event::Result {
            is_error: true,
            duration_ms: 1,
            total_cost_usd: 0.0,
            result: Some("interrupted".into()),
            prompts: 1,
            usage: None,
            turn_cost_usd: None,
        }),
    ] {
        apply(&mut items, &r);
    }
    assert!(
        !items.iter().any(|i| matches!(i, Item::Interrupted)),
        "the text was complete before the stop"
    );
}
