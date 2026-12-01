//! Review (#173): F6 stays in the floating panel; the thread it covers takes no keys.

use super::layout::ToggleRightPanel;
use super::worktree_thread_test::{fixture, open_thread};
use crate::ui::dock::DockPlacement;
use gpui::{px, size};

#[gpui::test]
fn overlay_contains_keyboard_focus(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    cx.simulate_resize(size(px(760.), px(640.)));
    ws.update_in(cx, |ws, window, cx| {
        for at in [DockPlacement::Left, DockPlacement::Right] {
            if ws.dock.read(cx).is_dock_open(at) {
                ws.toggle(at, window, cx);
            }
        }
    });
    thread.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.run_until_parked();
    cx.dispatch_action(ToggleRightPanel);
    cx.run_until_parked();
    assert!(ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_overlay()), "precondition: floats");
    cx.simulate_keystrokes("shift-f6");
    cx.run_until_parked();
    let (open, inside) = ws.update_in(cx, |ws, window, cx| {
        let inside = ws.dock_focus(DockPlacement::Right, window, cx).is_some_and(|(_, i)| i);
        (ws.dock.read(cx).is_dock_open(DockPlacement::Right), inside)
    });
    assert!(!open || inside, "keyboard focus escaped the open sheet");
}
