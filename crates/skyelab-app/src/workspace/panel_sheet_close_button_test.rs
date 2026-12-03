//! #251 item 1: at 900 × 720 the floating tools panel covers the thread header's toggles, so the sheet needs a close
//! control of its own (T3's sheet has one at its top right). Its tab bar draws a "Close panel" button, in view, that
//! closes the sheet and gives the keys back to the composer.

use super::layout::ToggleRightPanel;
use super::worktree_thread_test::{fixture, open_thread};
use crate::ui::dock::DockPlacement;
use crate::ui::test_support::snapshots;
use gpui::accesskit::Role;
use gpui::{Focusable as _, px, size};

#[gpui::test]
fn the_sheet_has_a_close_button_that_closes_it(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    cx.simulate_resize(size(px(900.), px(720.)));
    ws.update_in(cx, |ws, window, cx| {
        if ws.dock.read(cx).is_dock_open(DockPlacement::Right) {
            ws.toggle(DockPlacement::Right, window, cx);
        }
    });
    thread.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.run_until_parked();
    cx.dispatch_action(ToggleRightPanel);
    cx.run_until_parked();
    assert!(ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_overlay()), "precondition: the panel floats at 900");
    // The sheet's slide-in ends on the executor clock (animation.md).
    for _ in 0..40 {
        cx.executor().advance_clock(std::time::Duration::from_millis(16));
        cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.run_until_parked();
    }

    let tree = cx.update(|window, _| snapshots(window));
    let close = tree
        .iter()
        .find(|s| s.label() == Some("Close panel") && s.role() == Some(Role::Button))
        .expect("the sheet draws a Close panel button");
    assert!(!close.hidden(), "the close button is in the accessibility tree");
    let sheet = cx.debug_bounds("dock-overlay").expect("the sheet");
    let at = close.bounds().center();
    assert!(
        sheet.contains(&at) && at.y < sheet.top() + px(48.),
        "the button sits in the sheet's header: {:?} in {sheet:?}",
        close.bounds()
    );

    cx.simulate_click(at, gpui::Modifiers::none());
    cx.run_until_parked();
    assert!(
        !ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_dock_open(DockPlacement::Right)),
        "the button closed the sheet"
    );
    assert!(
        thread.update_in(cx, |t, window, cx| t.prompt.read(cx).focus_handle(cx).is_focused(window)),
        "the keys are back in the composer"
    );
}

#[gpui::test]
fn a_docked_panel_draws_no_close_button(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, _thread, cx) = open_thread(&f, cx);
    cx.simulate_resize(size(px(1940.), px(1290.)));
    if !ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_dock_open(DockPlacement::Right)) {
        cx.dispatch_action(ToggleRightPanel);
    }
    cx.run_until_parked();
    assert!(!ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_overlay()));
    let tree = cx.update(|window, _| snapshots(window));
    assert!(
        !tree.iter().any(|s| s.label() == Some("Close panel")),
        "beside the page the header toggle closes it: no second control"
    );
}
