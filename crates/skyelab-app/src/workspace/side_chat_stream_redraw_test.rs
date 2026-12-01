//! A side chat's streamed delta redraws only its own timeline, not the main thread's, in a window built as real ones
//! are (the window root over the workspace shell): issue #144, docs/gpui/redraw.md.

use crate::workspace::thread::composer::Submit;
use crate::workspace::worktree_thread_test::{fixture, open_thread_with, send, wait_until};

#[gpui::test]
fn a_side_chat_update_redraws_only_its_own_timeline(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread_with(&f, true, cx);
    send(cx);
    wait_until(cx, "the parent's turn ends", |cx| {
        thread.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running())
    });
    thread.update_in(cx, |t, window, cx| {
        t.prompt
            .update(cx, |p, cx| p.set_value("/side why is it slow?", window, cx));
        t.submit(Submit::Send, window, cx);
    });
    wait_until(cx, "the side chat pane", |cx| {
        ws.read_with(cx, |ws, _| ws.side_chats.len() == 1)
    });
    let side = ws.read_with(cx, |ws, cx| ws.side_chats[0].read(cx).view.clone());
    wait_until(cx, "the side chat's answer", |cx| {
        side.read_with(cx, |v, _| v.last_answer().is_some() && !v.turn_running())
    });
    cx.run_until_parked();
    crate::debug_renders::take_test_count("Timeline");
    crate::debug_renders::take_test_count("ThreadView");
    // Each notify stands for one streamed delta: the side chat's ThreadView is what a delta notifies.
    for _ in 0..5 {
        side.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
    }
    assert!(
        crate::debug_renders::take_test_count("ThreadView") >= 5,
        "the side chat redrew on each update"
    );
    assert_eq!(
        crate::debug_renders::take_test_count("Timeline"),
        5,
        "SIDE_CHAT_UPDATE_REDRAWS_MAIN_TIMELINE: only the side chat's own timeline renders"
    );
}
