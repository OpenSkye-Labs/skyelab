//! Review (#173): the keys stay in the floating panel, as in every other modal: F6, Tab and Shift-Tab never reach
//! the thread it covers.

use super::layout::ToggleRightPanel;
use super::worktree_thread_test::{Fixture, fixture, open_thread_with};
use super::{ThreadView, Workspace};
use crate::ui::dock::DockPlacement;
use gpui::{Entity, Focusable as _, VisualTestContext, px, size};

/// A thread in a window under the kit's root (it binds Tab), 760 pt wide, sidebar hidden, prompt focused, then the
/// tools panel opened: it floats and takes the keys.
fn floating<'a>(
    f: &Fixture,
    cx: &'a mut gpui::TestAppContext,
) -> (Entity<Workspace>, Entity<ThreadView>, &'a mut VisualTestContext) {
    let (ws, thread, cx) = open_thread_with(f, true, cx);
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
    (ws, thread, cx)
}

/// Whether the thread under the sheet (its timeline or its prompt) holds the keys.
fn thread_has_keys(thread: &Entity<ThreadView>, cx: &mut VisualTestContext) -> bool {
    thread.update_in(cx, |t, window, cx| {
        t.focus_handle(cx).contains_focused(window, cx)
            || t.prompt.read(cx).focus_handle(cx).contains_focused(window, cx)
    })
}

#[gpui::test]
fn overlay_contains_keyboard_focus(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, _thread, cx) = floating(&f, cx);
    cx.simulate_keystrokes("shift-f6");
    cx.run_until_parked();
    let (open, inside) = ws.update_in(cx, |ws, window, cx| {
        let inside = ws.dock_focus(DockPlacement::Right, window, cx).is_some_and(|(_, i)| i);
        (ws.dock.read(cx).is_dock_open(DockPlacement::Right), inside)
    });
    assert!(!open || inside, "keyboard focus escaped the open sheet");
}

#[gpui::test]
fn tab_never_leaves_the_floating_panel(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = floating(&f, cx);
    assert!(!thread_has_keys(&thread, cx), "precondition: the sheet took the keys");
    for key in ["tab", "shift-tab"] {
        for n in 0..16 {
            cx.simulate_keystrokes(key);
            cx.run_until_parked();
            assert!(
                ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_overlay()),
                "precondition: still floating"
            );
            assert!(
                !thread_has_keys(&thread, cx),
                "TAB_LEFT_THE_SHEET: {key} #{n} reached the covered thread"
            );
        }
    }
}
