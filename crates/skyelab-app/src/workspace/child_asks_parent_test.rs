//! Acceptance (#70): while a delegated child waits on the user's permission answer, its parent says so: the Lineage
//! link carries the ask, the strip reads "Subagent needs approval", and the parent's sidebar row shows Approval.
#![cfg(unix)]

use super::delegation_test::{open, rig, start, thread_id, wait_until};
use super::panels::Ask;
use super::thread_render::subagent_strip::waiting_label;
use gpui::TestAppContext;

#[gpui::test]
fn a_child_waiting_on_approval_shows_on_its_parent(cx: &mut TestAppContext) {
    let (rig, accounts, config) = rig();
    let (ws, cx) = open(&rig, accounts, config, cx);
    // The child's prompt is "permit": it asks to run `make deploy` and waits for the answer.
    let parent = start(
        &ws,
        rig.work_a,
        &format!("delegate {} permit", rig.work_b),
        cx,
    );
    let parent_id = thread_id(&parent, cx);
    wait_until(cx, "the child's link carries its approval ask", |cx| {
        parent.read_with(
            cx,
            |p, _| matches!(&p.children[..], [c] if c.ask == Some(Ask::Approval)),
        )
    });
    parent.read_with(cx, |p, _| {
        assert_eq!(
            waiting_label(&p.children).as_deref(),
            Some("Subagent needs approval")
        );
    });
    ws.read_with(cx, |ws, cx| {
        let rows = ws.live_rows(cx);
        assert_eq!(
            rows.get(&parent_id).and_then(|r| r.ask),
            Some(Ask::Approval),
            "the parent's sidebar row shows its child's approval"
        );
    });
    let child = parent.read_with(cx, |p, _| p.children[0].id);
    ws.read_with(cx, |ws, _| {
        assert!(
            ws.notices.iter().any(|n| n.as_ref() == format!("thread {child}")),
            "the child tells the user: {:?}",
            ws.notices
        );
    });
    // The parent's own row signature, which fires "Approval needed", has no ask: only the child's notice goes out.
    parent.read_with(cx, |p, _| {
        assert!(!super::thread_rows::row_sig(p).asks(), "the parent fires no approval notice of its own");
    });
    // Open in the strip shows the child waiting on the user.
    wait_until(cx, "the strip's Open drawn", |cx| {
        parent.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        cx.debug_bounds("subagent-strip-open").is_some()
    });
    let open = cx.debug_bounds("subagent-strip-open").expect("Open");
    cx.simulate_click(open.center(), gpui::Modifiers::none());
    wait_until(cx, "the child shown", |cx| {
        ws.read_with(cx, |ws, cx| ws.shows_thread(child, cx))
    });
}
