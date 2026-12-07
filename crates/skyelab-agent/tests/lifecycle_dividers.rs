//! Lifecycle dividers (#334): Claude's compaction line becomes one, a stored one round-trips through the store row
//! and replays as its row, model switches between turns merge, and rows stored before dividers existed load as before.

use skyelab_agent::timeline::{Item, Items, Record, apply};
use skyelab_agent::{Divider, Event, ModelPick};

fn rows(records: &[Record]) -> Vec<Item> {
    let mut items = Items::default();
    for r in records {
        apply(&mut items, r);
    }
    items.iter().cloned().collect()
}

fn pick(model: &str) -> ModelPick {
    ModelPick {
        model: model.into(),
        effort: Some("High".into()),
    }
}

fn switch(from: &str, to: &str) -> Record {
    Record::Agent(Event::Divider(Divider::ModelSwitch {
        from: pick(from),
        to: pick(to),
    }))
}

#[test]
fn claude_compact_boundary_is_a_compacted_divider() {
    let line = r#"{"type":"system","subtype":"compact_boundary","session_id":"s","compact_metadata":{"trigger":"manual","pre_tokens":27445,"post_tokens":1192}}"#;
    let event = Event::parse(line);
    assert_eq!(
        event,
        Event::Divider(Divider::Compacted {
            before: Some(27_445),
            after: Some(1_192)
        })
    );
    let shown = rows(&[Record::Prompt("hi".into()), Record::Agent(event)]);
    let Some(Item::Divider(d)) = shown.last() else {
        panic!("no divider row: {shown:?}");
    };
    assert_eq!(d.label(), "Context compacted 27k → 1.2k tokens");
}

#[test]
fn every_divider_round_trips_through_its_store_row_and_replays_as_its_row() {
    for d in [
        Divider::NewSession,
        Divider::Forked,
        Divider::Compacted {
            before: Some(9),
            after: None,
        },
        Divider::ModelSwitch {
            from: pick("Opus 4.6"),
            to: pick("Sonnet 4.6"),
        },
    ] {
        let record = Record::Agent(Event::Divider(d.clone()));
        let (kind, payload) = record.to_row();
        assert_eq!(kind, "agent", "the existing row kind: no schema change");
        let back = Record::from_row(kind, &payload).expect("a stored divider loads");
        assert_eq!(back, record);
        assert_eq!(rows(&[back]), vec![Item::Divider(d)]);
    }
}

#[test]
fn switches_in_a_row_merge_and_one_back_to_the_start_leaves_none() {
    let merged = rows(&[
        Record::Prompt("a".into()),
        switch("Opus 4.6", "Sonnet 4.6"),
        switch("Sonnet 4.6", "Haiku 4.5"),
    ]);
    assert_eq!(
        merged.last(),
        Some(&Item::Divider(Divider::ModelSwitch {
            from: pick("Opus 4.6"),
            to: pick("Haiku 4.5")
        }))
    );
    let undone = rows(&[
        Record::Prompt("a".into()),
        switch("Opus 4.6", "Sonnet 4.6"),
        switch("Sonnet 4.6", "Opus 4.6"),
    ]);
    assert_eq!(undone, vec![Item::Prompt("a".into())]);
    // Apart (a prompt between them), each switch keeps its own row.
    let apart = rows(&[
        switch("Opus 4.6", "Sonnet 4.6"),
        Record::Prompt("a".into()),
        switch("Sonnet 4.6", "Opus 4.6"),
    ]);
    assert_eq!(apart.len(), 3);
}

#[test]
fn rows_stored_before_dividers_existed_still_load() {
    // An older thread's rows: an init line, a prompt, a context reading and a result, as older builds stored them.
    let stored = [
        (
            "agent",
            r#"{"Init":{"session_id":"s1","model":"claude-opus-4-6"}}"#,
        ),
        ("prompt", r#""hello""#),
        ("agent", r#"{"Context":{"tokens":1200,"window":200000}}"#),
        (
            "agent",
            r#"{"Result":{"is_error":false,"duration_ms":10,"total_cost_usd":0.0,"result":"ok"}}"#,
        ),
    ];
    let records: Vec<Record> = stored
        .iter()
        .map(|(k, p)| Record::from_row(k, p).expect("an old row loads"))
        .collect();
    let shown = rows(&records);
    assert!(
        !shown.iter().any(|i| matches!(i, Item::Divider(_))),
        "{shown:?}"
    );
    assert_eq!(shown[0], Item::Prompt("hello".into()));
    assert!(matches!(shown[1], Item::Done { .. }), "{shown:?}");
}
