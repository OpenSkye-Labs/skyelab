//! A turn stopped while its reply was being written marks that text "(interrupted)", also when Claude sends the
//! cut-off text as a complete message before its interrupted result (#35), and also after a reload.

use skyelab_agent::timeline::{Item, Items, Record, apply};
use skyelab_agent::{Block, Event};

fn text(t: &str) -> Record {
    Record::Agent(Event::Assistant {
        content: vec![Block::Text { text: t.into() }],
    })
}

fn result(error: Option<&str>) -> Record {
    Record::Agent(Event::Result {
        is_error: error.is_some(),
        duration_ms: 46_000,
        total_cost_usd: 0.93,
        result: error.map(Into::into),
        prompts: 1,
        usage: None,
        turn_cost_usd: None,
    })
}

fn rows(records: &[Record]) -> Vec<Item> {
    let mut items = Items::default();
    for r in records {
        apply(&mut items, r);
    }
    items
        .iter()
        .filter(|i| !matches!(i, Item::Done { .. }))
        .cloned()
        .collect()
}

#[test]
fn text_a_stop_cut_off_is_marked_even_when_it_arrived_complete() {
    let got = rows(&[
        Record::Prompt("walk me through it".into()),
        text("walks the tree recursively. Play"),
        result(Some("interrupted")),
    ]);
    assert_eq!(
        got,
        vec![
            Item::Prompt("walk me through it".into()),
            Item::Text("walks the tree recursively. Play".into()),
            Item::Interrupted,
        ]
    );
}

#[test]
fn a_stored_partial_is_marked_once() {
    let got = rows(&[
        Record::Prompt("go".into()),
        Record::Agent(Event::Assistant {
            content: vec![
                Block::Text {
                    text: "Half".into(),
                },
                Block::Partial,
            ],
        }),
        result(Some("interrupted")),
    ]);
    assert_eq!(
        got.iter()
            .filter(|i| matches!(i, Item::Interrupted))
            .count(),
        1,
        "{got:?}"
    );
}

#[test]
fn a_finished_turn_or_a_failure_or_a_stop_after_a_tool_leaves_text_unmarked() {
    for records in [
        vec![Record::Prompt("go".into()), text("Done."), result(None)],
        vec![
            Record::Prompt("go".into()),
            text("Hm"),
            result(Some("API Error: 500")),
        ],
        vec![
            Record::Prompt("go".into()),
            text("I'll run the tests."),
            Record::Agent(Event::Assistant {
                content: vec![Block::ToolUse {
                    id: "t".into(),
                    name: "Bash".into(),
                    input: serde_json::json!({"command": "make test"}),
                }],
            }),
            result(Some("interrupted")),
        ],
    ] {
        let got = rows(&records);
        assert!(!got.contains(&Item::Interrupted), "{got:?}");
    }
}

#[test]
fn a_steer_sent_while_it_streamed_doesnt_hide_the_cut_text() {
    let got = rows(&[
        Record::Prompt("go".into()),
        Record::Agent(Event::Delta {
            kind: skyelab_agent::DeltaKind::Text,
            text: "Half".into(),
        }),
        Record::Steer("and tests".into()),
        text("Half"),
        result(Some("interrupted")),
    ]);
    assert_eq!(
        got,
        vec![
            Item::Prompt("go".into()),
            Item::Text("Half".into()),
            Item::Interrupted,
            Item::Steer("and tests".into()),
        ]
    );
}
