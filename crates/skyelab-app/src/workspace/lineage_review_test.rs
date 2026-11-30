//! Review findings on the parent's view of a child waiting on the user: the parent's own ask keeps its sidebar word,
//! and a parent opened after its child started waiting still says so.
#![cfg(unix)]

use super::OpenThread;
use super::delegation_test::{open, rig, start, thread_id, wait_until};
use super::panels::Ask;
use super::thread_model::{ApprovalItem, Item};
use gpui::TestAppContext;

#[gpui::test]
fn a_parent_keeps_its_own_ask_over_its_childs(cx: &mut TestAppContext) {
    let (rig, accounts, config) = rig();
    let (ws, cx) = open(&rig, accounts, config, cx);
    let parent = start(&ws, rig.work_a, &format!("delegate {} permit", rig.work_b), cx);
    let parent_id = thread_id(&parent, cx);
    wait_until(cx, "the child's approval on its link", |cx| {
        parent.read_with(cx, |p, _| {
            matches!(&p.children[..], [c] if c.ask == Some(Ask::Approval))
        })
    });
    // The parent's own agent asks a question meanwhile.
    parent.update(cx, |p, _| {
        p.items.push(Item::Approval(ApprovalItem {
            id: "q".into(),
            tool: skyelab_agent::QUESTION_TOOL.into(),
            summary: String::new(),
            input: String::new(),
            raw: serde_json::Value::Null,
            decision: None,
            rule: None,
        }))
    });
    ws.read_with(cx, |ws, cx| {
        assert_eq!(
            ws.live_rows(cx).get(&parent_id).and_then(|r| r.ask),
            Some(Ask::Input),
            "the parent's row shows its own question, not its child's approval"
        );
    });
}

#[gpui::test]
fn a_reopened_parent_shows_its_waiting_childs_ask(cx: &mut TestAppContext) {
    let (rig, accounts, config) = rig();
    let (ws, cx) = open(&rig, accounts, config, cx);
    let parent = start(&ws, rig.work_a, &format!("delegate {} permit", rig.work_b), cx);
    let parent_id = thread_id(&parent, cx);
    wait_until(cx, "the child's approval on its link", |cx| {
        parent.read_with(cx, |p, _| {
            matches!(&p.children[..], [c] if c.ask == Some(Ask::Approval))
        })
    });
    wait_until(cx, "the parent's turn done", |cx| {
        parent.read_with(cx, |p, _| p.live_status() == crate::ui::Status::Idle)
    });
    ws.update_in(cx, |ws, window, cx| ws.close_thread(&parent, window, cx));
    cx.run_until_parked();
    cx.dispatch_action(OpenThread { id: parent_id });
    let mut view = None;
    wait_until(cx, "the parent open again with its child listed", |cx| {
        view = ws.read_with(cx, |ws, cx| ws.open_view(parent_id, cx));
        view.as_ref()
            .is_some_and(|v| v.read_with(cx, |p, _| !p.children.is_empty()))
    });
    let view = view.expect("waited");
    wait_until(cx, "the reopened parent's link carries the child's ask", |cx| {
        view.read_with(cx, |p, _| {
            matches!(&p.children[..], [c] if c.ask == Some(Ask::Approval))
        })
    });
}

/// Codex reports a tool's result as the MCP result object: the start row links its child from the text inside it.
#[test]
fn a_codex_start_result_links_its_child() {
    let start = serde_json::json!({"project_id": 2, "prompt": "x"});
    let tool = super::thread_model::ToolItem {
        id: "t".into(),
        name: "mcp__skyelab__start_thread".into(),
        input: start.to_string(),
        raw: start,
        result: Some(r#"{"content":[{"type":"text","text":"{\"thread_id\":7}"}]}"#.into()),
        is_error: false,
        edit_start: None,
    };
    let row = super::skyelab_tools::row(&tool, true, |id| (id == 7).then(|| "child".into()))
        .expect("ours");
    assert_eq!(row.child, Some((7, "child".into())));
}
