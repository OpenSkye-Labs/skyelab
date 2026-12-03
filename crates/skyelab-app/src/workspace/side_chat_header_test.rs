//! #260 item 6: a side chat's header shows Bring back only once there is an answer to bring (the empty chat already
//! says what it does), instead of a disabled button alone in an otherwise empty header.

use crate::workspace::thread::composer::Submit;
use crate::workspace::worktree_thread_test::{fixture, open_thread, send, wait_until};
use gpui::VisualTestContext;

fn drawn(cx: &mut VisualTestContext, id: &'static str) -> bool {
    cx.update(|window, _| crate::ui::test_support::snapshots(window))
        .into_iter()
        .any(|s| s.path().last() == Some(&gpui::ElementId::Name(id.into())))
}

#[gpui::test]
fn bring_back_waits_for_an_answer(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    send(cx);
    wait_until(cx, "the parent's turn ends", |cx| {
        thread.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running())
    });
    thread.update_in(cx, |t, window, cx| {
        t.prompt.update(cx, |p, cx| p.set_value("/side", window, cx));
        t.submit(Submit::Send, window, cx);
    });
    wait_until(cx, "the side chat pane", |cx| ws.read_with(cx, |ws, _| ws.side_chats.len() == 1));
    let side = ws.read_with(cx, |ws, cx| ws.side_chats[0].read(cx).view.clone());
    wait_until(cx, "the side chat's row", |cx| side.read_with(cx, |v, _| v.thread.is_some()));
    cx.run_until_parked();
    assert!(!drawn(cx, "side-chat-bring-back"), "EARLY: Bring back before any answer");

    side.update_in(cx, |t, window, cx| {
        t.prompt.update(cx, |p, cx| p.set_value("what is it", window, cx));
        t.submit(Submit::Send, window, cx);
    });
    wait_until(cx, "its answer", |cx| side.read_with(cx, |v, _| v.last_answer().is_some() && !v.turn_running()));
    cx.run_until_parked();
    assert!(drawn(cx, "side-chat-bring-back"), "LATE: no Bring back once it answered");
}
