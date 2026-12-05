//! #289.4: a reply written after a tool ran streams like any other, shaped as a recorded Claude turn: thinking, text,
//! a tool call and its result, then the reply's text deltas. Each delta grows one streaming row, so the reply shows
//! as it is written, never only when its complete block lands.

use serde_json::json;
use skyelab_agent::timeline::{Item, Items, Record, apply};
use skyelab_agent::{Block, DeltaKind, Event};

fn agent(content: Vec<Block>) -> Record {
    Record::Agent(Event::Assistant { content })
}

fn delta(kind: DeltaKind, t: &str) -> Record {
    Record::Agent(Event::Delta {
        kind,
        text: t.into(),
    })
}

fn streaming(items: &Items) -> Option<String> {
    items.iter().find_map(|i| match i {
        Item::Live {
            kind: DeltaKind::Text,
            text,
        } => Some(text.clone()),
        _ => None,
    })
}

#[test]
fn a_reply_after_a_tool_result_streams_delta_by_delta() {
    let mut items = Items::default();
    for r in [
        Record::Prompt("run it".into()),
        delta(DeltaKind::Thinking, "The user wants"),
        agent(vec![Block::Thinking {
            thinking: "The user wants".into(),
        }]),
        delta(DeltaKind::Text, "Running it."),
        agent(vec![Block::Text {
            text: "Running it.".into(),
        }]),
        agent(vec![Block::ToolUse {
            id: "toolu_1".into(),
            name: "Bash".into(),
            input: json!({ "command": "make test" }),
        }]),
        Record::Agent(Event::User {
            content: vec![Block::ToolResult {
                tool_use_id: "toolu_1".into(),
                content: json!("ok"),
                is_error: false,
                edit_start: None,
            }],
        }),
    ] {
        apply(&mut items, &r);
    }
    let mut so_far = String::new();
    for part in ["All", " tests", " pass."] {
        let changed = apply(&mut items, &delta(DeltaKind::Text, part));
        so_far.push_str(part);
        assert!(changed.is_some(), "the delta changed a row");
        assert_eq!(streaming(&items).as_deref(), Some(so_far.as_str()));
    }
    apply(
        &mut items,
        &agent(vec![Block::Text {
            text: so_far.clone(),
        }]),
    );
    assert_eq!(streaming(&items), None, "the complete block settles it");
    assert_eq!(items.iter().last(), Some(&Item::Text(so_far)));
}
