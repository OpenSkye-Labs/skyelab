//! Acceptance (#159): two side chats opened empty get different names, in their tabs and in the details list.

use super::*;
use crate::workspace::worktree_thread_test::{fixture, open_thread, send, wait_until};

#[gpui::test]
fn empty_side_chats_are_numbered(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    send(cx);
    wait_until(cx, "the parent's turn ends", |cx| {
        thread.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running())
    });
    for n in 1..=2 {
        thread.update(cx, |_, cx| {
            cx.emit(ThreadViewEvent::Side(SideAsk::New(None)))
        });
        wait_until(cx, "the side chat pane", |cx| {
            ws.read_with(cx, |ws, _| ws.side_chats.len() == n)
        });
    }
    cx.run_until_parked();
    let mut tabs: Vec<String> = ws.read_with(cx, |ws, cx| {
        ws.side_chats
            .iter()
            .map(|p| p.read(cx).view.read(cx).title().to_string())
            .collect()
    });
    tabs.sort();
    assert_eq!(tabs, ["Side chat", "Side chat 2"]);
    let mut listed: Vec<String> = thread.read_with(cx, |t, _| {
        t.details
            .side_chats
            .iter()
            .map(|(_, t)| t.to_string())
            .collect()
    });
    listed.sort();
    assert_eq!(listed, tabs);
}
