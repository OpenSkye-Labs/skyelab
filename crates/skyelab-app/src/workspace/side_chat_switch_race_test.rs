//! A side chat made for a thread that isn't shown stays out of the dock until its thread shows.

use crate::workspace::NewThread;
use crate::workspace::side_chat::SideAsk;
use crate::workspace::thread::ThreadViewEvent;
use crate::workspace::worktree_thread_test::{fixture, open_thread, send, wait_until};

#[gpui::test]
fn a_side_chat_made_while_another_thread_shows_stays_out(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, a, cx) = open_thread(&f, cx);
    send(cx);
    wait_until(cx, "turn ends", |cx| {
        a.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running())
    });
    cx.dispatch_action(NewThread);
    cx.run_until_parked();
    a.update(cx, |_, cx| cx.emit(ThreadViewEvent::Side(SideAsk::New(None))));
    wait_until(cx, "side chat made", |cx| {
        ws.read_with(cx, |ws, _| ws.side_chats.len() == 1)
    });
    cx.run_until_parked();
    let docked = ws.read_with(cx, |ws, cx| {
        let id = ws.side_chats[0].entity_id().into();
        ws.dock.read(cx).panel(id).is_some()
    });
    assert!(!docked, "SIDE_CHAT_ON_OTHER_THREAD");
}
