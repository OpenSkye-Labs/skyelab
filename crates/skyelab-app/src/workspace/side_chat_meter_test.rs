//! A side chat's footer leaves out its thread's changes and branch but keeps its own context meter.

use crate::workspace::thread::composer::Submit;
use crate::workspace::worktree_thread_test::{fixture, open_thread, send, wait_until};

#[gpui::test]
fn a_side_chat_footer_keeps_its_own_context_meter(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    send(cx);
    wait_until(cx, "the parent's turn ends", |cx| {
        thread.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running())
    });
    thread.update_in(cx, |t, window, cx| {
        t.prompt.update(cx, |p, cx| p.set_value("/side hi", window, cx));
        t.submit(Submit::Send, window, cx);
    });
    wait_until(cx, "the side chat pane", |cx| {
        ws.read_with(cx, |ws, _| ws.side_chats.len() == 1)
    });
    let side = ws.read_with(cx, |ws, cx| ws.side_chats[0].read(cx).view.clone());
    wait_until(cx, "the side chat's first answer", |cx| {
        side.read_with(cx, |v, _| v.last_answer().is_some() && !v.turn_running())
    });
    // The fake ends a "context" turn at 85% of its window, so the side chat has a meter of its own.
    side.update_in(cx, |v, window, cx| v.submit_remote("context", window, cx))
        .expect("sent");
    wait_until(cx, "the side chat's meter", |cx| {
        side.read_with(cx, |v, _| v.context_meter().is_some() && !v.turn_running())
    });
    cx.run_until_parked();
    let id = side.entity_id();
    let group = cx.debug_bounds(Box::leak(format!("footer-item-3-{id}").into_boxed_str()));
    assert!(group.is_some_and(|b| b.size.width > gpui::px(0.)), "SIDE_CONTEXT_METER_MISSING");
    let changes = cx.debug_bounds(Box::leak(format!("footer-branch-{id}").into_boxed_str()));
    assert!(changes.is_none(), "a side chat shows no branch of its own");
}
