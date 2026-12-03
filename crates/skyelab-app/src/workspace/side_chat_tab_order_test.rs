//! #188 item 3: a thread's dock tabs keep their order and their active tab across a switch to another thread and
//! back. The side chats left the dock and came back appended, so "Side chat, Side chat 2, Changes" became "Changes,
//! Side chat, Side chat 2".

use super::follow_test::with_side_chat;
use crate::ui::dock::{DockPlacement, PanelId};
use crate::workspace::files::OpenFileTree;
use crate::workspace::thread::composer::Submit;
use crate::workspace::worktree_thread_test::{fixture, open_thread, wait_until};
use crate::workspace::{NewThread, OpenThread, Workspace};
use gpui::{Entity, VisualTestContext};

/// The right dock's tabs in order, and the active one.
fn tabs(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> (Vec<PanelId>, Option<PanelId>) {
    ws.read_with(cx, |ws, cx| {
        let tabs = ws
            .dock
            .read(cx)
            .tabs(DockPlacement::Right)
            .expect("a right dock");
        let active = tabs.panels.get(tabs.active_ix).copied();
        (tabs.panels, active)
    })
}

#[gpui::test]
fn dock_tabs_keep_their_order_and_active_tab_across_a_thread_switch(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, a, cx) = open_thread(&f, cx);
    with_side_chat(&ws, &a, cx);
    a.update_in(cx, |t, window, cx| {
        t.prompt
            .update(cx, |p, cx| p.set_value("/side", window, cx));
        t.submit(Submit::Send, window, cx);
    });
    wait_until(cx, "the second side chat", |cx| {
        ws.read_with(cx, |ws, _| ws.side_chats.len() == 2)
    });
    // The issue's order: the side chats, then a tab that stays with the folder (Changes there, Files here: this
    // fixture's folder isn't a git checkout).
    cx.dispatch_action(OpenFileTree);
    cx.run_until_parked();
    let a_id = a
        .read_with(cx, |t, _| t.thread.as_ref().map(|t| t.id))
        .expect("A's row");
    // The second side chat is the tab shown.
    let second: PanelId = ws.read_with(cx, |ws, _| ws.side_chats[1].entity_id().into());
    ws.update_in(cx, |ws, window, cx| {
        ws.dock
            .update(cx, |d, cx| d.select_panel(second, window, cx))
    });
    cx.run_until_parked();
    let before = tabs(&ws, cx);
    assert_eq!(
        before.0.len(),
        4,
        "precondition: two side chats, Files and \"+\" {before:?}"
    );
    assert_eq!(before.1, Some(second));
    let sides: Vec<PanelId> = ws.read_with(cx, |ws, _| {
        ws.side_chats.iter().map(|p| p.entity_id().into()).collect()
    });
    assert_eq!(
        before.0[0..2],
        sides[..],
        "precondition: the side chats, then Files, then \"+\" (last, #260)"
    );

    a.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.dispatch_action(NewThread);
    cx.run_until_parked();
    assert_ne!(
        tabs(&ws, cx).0,
        before.0,
        "precondition: the draft shows none of A's side chats"
    );
    cx.dispatch_action(OpenThread { id: a_id });
    cx.run_until_parked();
    assert_eq!(
        tabs(&ws, cx),
        before,
        "same tabs, same order, same tab shown"
    );
}
