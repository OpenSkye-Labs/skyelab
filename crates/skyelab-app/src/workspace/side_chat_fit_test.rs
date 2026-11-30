//! #69: at the default 1200×800 window with the sidebar open, a side chat in the tools panel keeps its composer's
//! Send and its footer's chips inside the window (they were cut at its right edge).

use super::*;
use crate::ui::test_support::snapshots;
use crate::workspace::worktree_thread_test::{fixture, open_thread, send, wait_until};
use gpui::{px, size};

#[gpui::test]
fn a_side_chat_in_the_tools_panel_fits_the_window(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    cx.simulate_resize(size(px(1200.), px(800.)));
    send(cx);
    wait_until(cx, "the parent's turn ends", |cx| {
        thread.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running())
    });
    thread.update(cx, |_, cx| {
        cx.emit(ThreadViewEvent::Side(SideAsk::New(None)))
    });
    wait_until(cx, "the side chat pane", |cx| {
        ws.read_with(cx, |ws, _| ws.side_chats.len() == 1)
    });
    cx.run_until_parked();
    // Drawn twice (the thread and its side chat): every copy must end inside the window.
    let spills: Vec<_> = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .filter(|s| s.visible())
        .filter(|s| {
            s.label().is_some_and(|l| {
                l.starts_with("Send") || l == "Local checkout" || l.starts_with("Switch machine")
            })
        })
        .filter(|s| s.bounds().right() > px(1200.5))
        .map(|s| (s.label().map(str::to_owned), s.bounds()))
        .collect();
    let shown = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .filter(|s| s.label().is_some_and(|l| l.starts_with("Send")))
        .count();
    assert!(
        shown >= 2,
        "precondition: both composers are drawn ({shown} Send)"
    );
    assert!(spills.is_empty(), "SIDE_CHAT_SPILLS: {spills:?}");
}
