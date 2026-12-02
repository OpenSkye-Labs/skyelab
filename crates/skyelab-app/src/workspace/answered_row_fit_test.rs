//! Acceptance (#155): an answered question's row stays inside the chat column, its long question cut there, and
//! keeps the whole question as its accessible name.

use super::claude_folded_turns_test::one_view;
use super::thread_model::{ApprovalItem, Item};
use crate::ui::test_support::snapshots;
use gpui::{TestAppContext, px, size};
use serde_json::json;
use skyelab_agent::Decision;
use skyelab_core::Provider;
use std::path::Path;

#[gpui::test]
fn a_long_answered_question_stays_inside_the_chat_column(cx: &mut TestAppContext) {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, Provider::Claude, bin, None);
    cx.simulate_resize(size(px(900.), px(700.)));
    let question = "Which of the three storage layouts should the importer use when a folder holds both the old \
                    flat export and the newer nested one, given that the nested one keeps attachments beside each \
                    note while the flat one keeps them in a single shared folder at the top of the export?"
        .to_owned();
    assert!(question.len() > 250);
    // A long reply wraps at the column's width, so its box is the column.
    let reply = "The importer reads every file once. ".repeat(20);
    one.view.update(cx, |v, cx| {
        v.items.push(Item::Prompt("p".into()));
        v.items.push(Item::Approval(ApprovalItem {
            id: "q-long".into(),
            tool: skyelab_agent::QUESTION_TOOL.into(),
            summary: String::new(),
            input: String::new(),
            raw: json!({"questions": [{"question": question, "options": [
                {"label": "Nested", "description": ""}, {"label": "Flat", "description": ""}
            ]}]}),
            decision: Some(Decision::AllowOnce),
            rule: None,
        }));
        v.items.push(Item::Text(reply));
        v.lists.reset(v.items.len(), cx);
        cx.notify();
    });
    super::shown_text::clear();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let column = cx.debug_bounds("reply-text").expect("the reply is drawn");
    // What is drawn: the question cut with "…", no wider than the column.
    let (drawn, width) = super::shown_text::shown("settled-text-q-long")
        .into_iter()
        .next()
        .expect("the answered question's text is drawn");
    assert!(drawn.ends_with('…'), "the long question isn't cut: {drawn:?}");
    assert!(width <= column.size.width, "the drawn question ({width:?}) is wider than the column {column:?}");
    let row = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some(question.as_str()))
        .expect("the answered row is a node named by the whole question");
    let b = row.bounds();
    assert!(
        b.right() <= column.right() + px(0.5),
        "the answered row {b:?} runs past the chat column {column:?}"
    );
}
