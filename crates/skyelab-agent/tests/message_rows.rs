//! #332: a prompt or steer is dated when it arrives (and keeps that time), and a turn that answered nothing is an
//! empty response.

use skyelab_agent::timeline::cards::empty_reply;
use skyelab_agent::timeline::{Item, Items, Record, apply, replay, stamp_done};
use skyelab_agent::{Block, Event};

fn text(t: &str) -> Record {
    Record::Agent(Event::Assistant {
        content: vec![Block::Text { text: t.into() }],
    })
}

fn tool() -> Record {
    Record::Agent(Event::Assistant {
        content: vec![Block::ToolUse {
            id: "t1".into(),
            name: "Bash".into(),
            input: serde_json::json!({ "command": "ls" }),
        }],
    })
}

fn result(is_error: bool) -> Record {
    Record::Agent(Event::Result {
        is_error,
        duration_ms: 1000,
        total_cost_usd: 0.0,
        result: None,
        prompts: 1,
        usage: None,
        turn_cost_usd: None,
    })
}

fn build(records: &[Record]) -> Items {
    let mut items = Items::default();
    for (at, r) in records.iter().enumerate() {
        replay(&mut items, r, at as i64 * 100, None);
    }
    items
}

#[test]
fn prompts_and_steers_keep_the_time_they_arrived() {
    let items = build(&[
        Record::Prompt("go".into()),
        text("ok"),
        Record::Steer("and tests".into()),
        result(false),
    ]);
    assert_eq!(
        items.sent_at(0),
        Some(0),
        "the prompt is dated by its own record"
    );
    assert_eq!(items.sent_at(2), Some(200), "the steer too");
    assert_eq!(items.sent_at(1), None, "a reply is not a sent message");
}

#[test]
fn a_record_that_adds_nothing_does_not_move_a_prompts_time() {
    let mut items = Items::default();
    apply(&mut items, &Record::Prompt("go".into()));
    stamp_done(&mut items, 10);
    // An empty delta adds no row: the prompt is still last.
    apply(
        &mut items,
        &Record::Agent(Event::Delta {
            kind: skyelab_agent::DeltaKind::Text,
            text: String::new(),
        }),
    );
    stamp_done(&mut items, 99);
    assert_eq!(items.sent_at(0), Some(10));
}

#[test]
fn an_old_list_without_times_has_none() {
    let items: Items = vec![Item::Prompt("old".into())].into();
    assert_eq!(items.sent_at(0), None);
}

#[test]
fn a_turn_that_answered_nothing_is_an_empty_response() {
    let items = build(&[Record::Prompt("go".into()), result(false)]);
    assert!(empty_reply(&items, 1));
}

#[test]
fn a_turn_with_text_tools_or_an_error_is_not_empty() {
    let answered = build(&[Record::Prompt("go".into()), text("hi"), result(false)]);
    assert!(!empty_reply(&answered, 2));
    let worked = build(&[Record::Prompt("go".into()), tool(), result(false)]);
    let done = worked.len() - 1;
    assert!(!empty_reply(&worked, done));
    let failed = build(&[Record::Prompt("go".into()), result(true)]);
    assert!(
        !empty_reply(&failed, 1),
        "a failed turn says so on its divider"
    );
    // The second turn answered nothing, though the first did.
    let second = build(&[
        Record::Prompt("go".into()),
        text("hi"),
        result(false),
        Record::Prompt("again".into()),
        result(false),
    ]);
    assert!(empty_reply(&second, 4));
    assert!(!empty_reply(&second, 0), "only a divider row can be one");
}

/// Review on #346: a prompt sent while the turn ran (not Claude's: no steer) comes after the turn's answer, and the
/// turn still answered.
#[test]
fn a_prompt_sent_mid_turn_leaves_the_answer_counted() {
    let items = build(&[
        Record::Prompt("a".into()),
        text("answer"),
        Record::Prompt("b".into()),
        result(false),
    ]);
    assert!(!empty_reply(&items, 3), "MID_TURN_PROMPT_EMPTIED_THE_TURN");
}
