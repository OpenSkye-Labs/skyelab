//! Acceptance (#261): the terminal drawer's tab bar has a Hide terminal button. It closes the drawer and keeps the
//! shell running; only the trash ends one.

use super::worktree_thread_test::{fixture, open_thread, wait_until};
use super::*;
use crate::ui::dock::DockPlacement;
use crate::ui::test_support::snapshots;

#[gpui::test]
fn hide_closes_the_drawer_and_keeps_the_shell(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, _thread, cx) = open_thread(&f, cx);
    cx.dispatch_action(NewTerminal);
    wait_until(cx, "a terminal", |cx| ws.read_with(cx, |ws, _| ws.terminals.len() == 1));
    let open = |cx: &mut gpui::VisualTestContext| {
        ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_dock_open(DockPlacement::Bottom))
    };
    assert!(open(cx), "precondition: the drawer is open");
    cx.run_until_parked();
    let names: Vec<_> = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .filter_map(|s| s.label().map(str::to_owned))
        .collect();
    assert!(names.iter().any(|n| n == "Hide terminal"), "NO_HIDE_BUTTON: {names:?}");
    let at = cx.debug_bounds("terminal-hide").expect("NO_HIDE_BUTTON drawn");
    cx.simulate_click(at.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    assert!(!open(cx), "Hide terminal closes the drawer");
    let panel = ws.read_with(cx, |ws, _| {
        assert_eq!(ws.terminals.len(), 1, "the tab is kept");
        ws.terminals[0].clone()
    });
    panel.read_with(cx, |p, cx| {
        assert!(
            p.panes.iter().all(|pane| pane.view.read(cx).terminal().exit_status().is_none()),
            "the shell keeps running"
        )
    });
    // ⌘J brings back the same shell, not a new one.
    cx.dispatch_action(ToggleBottomPanel);
    cx.run_until_parked();
    assert!(open(cx));
    assert_eq!(ws.read_with(cx, |ws, _| ws.terminals.len()), 1, "the same tab comes back");
}
