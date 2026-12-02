//! Calls waiting on an approval, on 0.1.8-nightly.20261130:
//! - #77: calls the agent sent after one that waits for approval haven't started (Claude runs them after the
//!   answer, and may ask for each in turn), so they read "queued" with no spinner, not "running".
//! - #37 / #63: an Edit whose ask waits draws only its header in the timeline: the approval card holds the diff,
//!   numbered by the file's lines, so the change isn't shown twice with two different numberings.

use super::claude_folded_turns_test::one_view;
use super::shell_card::call_status;
use super::thread_model::{ApprovalItem, Item, Items, Record, ToolItem, apply};
use skyelab_agent::Decision;
use gpui::TestAppContext;
use serde_json::{Value, json};
use skyelab_agent::{Block, Event};
use skyelab_core::Provider;
use std::path::Path;

fn edit_input() -> Value {
    json!({"file_path": "/w/src/main.rs", "old_string": "fn main() {\n    a();\n}", "new_string": "fn main() {\n    b();\n    c();\n}"})
}

/// A turn whose step sent a Read, an Edit and a Bash call, with the Edit waiting for approval.
fn turn() -> Items {
    let mut items = Items::default();
    apply(&mut items, &Record::Prompt("go".into()));
    let call = |id: &str, name: &str, input: Value| Block::ToolUse {
        id: id.into(),
        name: name.into(),
        input,
    };
    apply(
        &mut items,
        &Record::Agent(Event::Assistant {
            content: vec![
                call("r0", "Read", json!({"file_path": "/w/src/lib.rs"})),
                call("e1", "Edit", edit_input()),
                call("b1", "Bash", json!({"command": "npm test", "description": "Run the tests"})),
            ],
        }),
    );
    items.push(Item::Approval(ApprovalItem {
        id: "perm-1".into(),
        tool: "Edit".into(),
        summary: "/w/src/main.rs".into(),
        input: serde_json::to_string_pretty(&edit_input()).expect("json"),
        raw: edit_input(),
        decision: None,
        rule: None,
    }));
    items
}

fn tool<'a>(items: &'a Items, id: &str) -> &'a ToolItem {
    items
        .iter()
        .find_map(|i| match i {
            Item::Tool(t) if t.id == id => Some(t),
            _ => None,
        })
        .expect("the call's row")
}

#[test]
fn calls_behind_a_waiting_approval_read_queued() {
    let items = turn();
    assert_eq!(call_status(&items, tool(&items, "e1"), true), "waiting for approval");
    assert_eq!(
        call_status(&items, tool(&items, "b1"), true),
        "queued",
        "BUG: a call that hasn't started reads running"
    );
    assert_eq!(
        call_status(&items, tool(&items, "r0"), true),
        "running",
        "a call sent before the waiting one may really run"
    );
}

#[test]
fn once_answered_the_next_call_runs() {
    let mut items = turn();
    for i in items.iter_mut() {
        if let Item::Approval(a) = i {
            a.decision = Some(Decision::AllowOnce);
        }
    }
    assert_eq!(call_status(&items, tool(&items, "b1"), true), "running");
    // With its agent gone, a queued call never ran.
    assert_eq!(
        call_status(&turn(), tool(&turn(), "b1"), false),
        "interrupted"
    );
}

#[gpui::test]
fn a_waiting_edit_draws_only_its_header(cx: &mut TestAppContext) {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, Provider::Claude, bin, None);
    one.view.update(cx, |v, cx| {
        v.items = turn();
        v.lists.reset(v.items.len(), cx);
        cx.notify();
    });
    cx.run_until_parked();
    let card = cx.debug_bounds("edit-card").expect("the Edit's row is drawn");
    assert!(
        card.size.height <= gpui::px(40.),
        "BUG: the waiting Edit draws its diff above the approval's: {card:?}"
    );
}

/// The Edit card's height for `items` drawn in a Claude thread.
fn edit_card_height(items: Items, cx: &mut TestAppContext) -> gpui::Pixels {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, Provider::Claude, bin, None);
    one.view.update(cx, |v, cx| {
        v.items = items;
        v.lists.reset(v.items.len(), cx);
        cx.notify();
    });
    cx.run_until_parked();
    cx.debug_bounds("edit-card").expect("the card is drawn").size.height
}

#[gpui::test]
fn once_answered_the_edit_shows_its_diff(cx: &mut TestAppContext) {
    let mut items = turn();
    for i in items.iter_mut() {
        if let Item::Approval(a) = i {
            a.decision = Some(Decision::AllowOnce);
        }
    }
    assert!(edit_card_height(items, cx) > gpui::px(40.), "the diff is back");
}

#[gpui::test]
fn a_waiting_write_draws_only_its_header(cx: &mut TestAppContext) {
    let write = json!({"file_path": "/w/new.rs", "content": "a\nb\nc"});
    let mut items = Items::default();
    apply(&mut items, &Record::Prompt("go".into()));
    apply(
        &mut items,
        &Record::Agent(Event::Assistant {
            content: vec![Block::ToolUse {
                id: "w1".into(),
                name: "Write".into(),
                input: write.clone(),
            }],
        }),
    );
    items.push(Item::Approval(ApprovalItem {
        id: "perm-2".into(),
        tool: "Write".into(),
        summary: "/w/new.rs".into(),
        input: serde_json::to_string_pretty(&write).expect("json"),
        raw: write,
        decision: None,
        rule: None,
    }));
    assert!(edit_card_height(items, cx) <= gpui::px(40.));
}
