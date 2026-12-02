//! #144: a side chat tab belongs to its thread. Switching threads shows only the shown thread's side chats; the
//! others come back with their thread, and one the user closed stays closed.

use crate::ui::dock::DockPlacement;
use crate::workspace::thread::ThreadView;
use crate::workspace::thread::composer::Submit;
use crate::workspace::worktree_thread_test::{fixture, open_thread, send, wait_until};
use crate::workspace::{NewThread, OpenThread, Workspace};
use gpui::{Entity, VisualTestContext};

/// Sends a first message on `thread`, then asks it for a side chat; returns the side chat's row id.
pub(in crate::workspace) fn with_side_chat(
    ws: &Entity<Workspace>,
    thread: &Entity<ThreadView>,
    cx: &mut VisualTestContext,
) -> i64 {
    send(cx);
    wait_until(cx, "the turn ends", |cx| {
        thread.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running())
    });
    let before = ws.read_with(cx, |ws, _| ws.side_chats.len());
    thread.update_in(cx, |t, window, cx| {
        t.prompt
            .update(cx, |p, cx| p.set_value("/side", window, cx));
        t.submit(Submit::Send, window, cx);
    });
    wait_until(cx, "the side chat pane", |cx| {
        ws.read_with(cx, |ws, _| ws.side_chats.len() == before + 1)
    });
    ws.read_with(cx, |ws, cx| ws.side_chats[before].read(cx).id)
}

/// The side chats (by row id) docked on the right now.
pub(super) fn docked(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> Vec<i64> {
    ws.read_with(cx, |ws, cx| {
        let tabs = ws
            .dock
            .read(cx)
            .tabs(DockPlacement::Right)
            .map(|t| t.panels)
            .unwrap_or_default();
        ws.side_chats
            .iter()
            .filter(|p| tabs.contains(&p.entity_id().into()))
            .map(|p| p.read(cx).id)
            .collect()
    })
}

pub(super) fn row(thread: &Entity<ThreadView>, cx: &mut VisualTestContext) -> i64 {
    thread
        .read_with(cx, |t, _| t.thread.as_ref().map(|t| t.id))
        .expect("row")
}

#[gpui::test]
fn side_chat_tabs_follow_their_thread(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, a, cx) = open_thread(&f, cx);
    let a_side = with_side_chat(&ws, &a, cx);
    let a_id = row(&a, cx);
    assert_eq!(docked(&ws, cx), [a_side]);

    cx.dispatch_action(NewThread);
    cx.run_until_parked();
    assert_eq!(
        docked(&ws, cx),
        Vec::<i64>::new(),
        "a draft shows no thread's side chat"
    );
    let b = ws
        .read_with(cx, |ws, _| ws.open_threads.last().cloned())
        .expect("B");
    b.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    let b_side = with_side_chat(&ws, &b, cx);
    let b_id = row(&b, cx);
    assert_eq!(
        docked(&ws, cx),
        [b_side],
        "B shows its own side chat, not A's"
    );

    for (id, side) in [(a_id, a_side), (b_id, b_side), (a_id, a_side)] {
        cx.dispatch_action(OpenThread { id });
        cx.run_until_parked();
        assert_eq!(
            docked(&ws, cx),
            [side],
            "only thread {id}'s side chat shows"
        );
    }

    // A side chat the user closes stays closed across switches.
    ws.update_in(cx, |ws, window, cx| {
        let panel = ws
            .side_chats
            .iter()
            .find(|p| p.read(cx).id == a_side)
            .cloned()
            .expect("A's");
        ws.dock
            .update(cx, |dock, cx| dock.remove_panel(panel, window, cx));
    });
    cx.dispatch_action(OpenThread { id: b_id });
    cx.run_until_parked();
    cx.dispatch_action(OpenThread { id: a_id });
    cx.run_until_parked();
    assert_eq!(
        docked(&ws, cx),
        Vec::<i64>::new(),
        "a closed side chat stays closed"
    );
}
