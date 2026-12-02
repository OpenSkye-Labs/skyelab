//! Rule 4 of the focus model: when the focused element disappears the workspace lands the focus by one rule, never on
//! nothing; and landing never takes the focus from a terminal or a browser pane that holds it.

use super::focus_rig::{named, rig_with_threads, stop};
use gpui::TestAppContext;

#[gpui::test]
fn a_focused_control_that_disappears_lands_on_the_composer(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(1, cx);
    let id = r.thread("Shown", cx);
    let _view = r.open(id, cx);
    // A popover opened from its header button and closed with Esc: its button had the focus, nothing to give it back to.
    cx.update(|window, cx| window.blur(cx));
    cx.run_until_parked();
    cx.dispatch_action(super::layout::ToggleRightPanel);
    cx.run_until_parked();
    cx.dispatch_action(super::layout::ToggleRightPanel); // the focused panel tab goes away
    cx.run_until_parked();
    assert_eq!(named(cx), "Message prompt");
}

#[gpui::test]
fn landing_leaves_a_focused_terminal_alone(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(1, cx);
    let id = r.thread("Shown", cx);
    let _view = r.open(id, cx);
    cx.dispatch_action(crate::workspace::NewTerminal);
    cx.run_until_parked();
    let term = cx.update(|window, cx| window.focused(cx)).expect("the terminal took the focus");
    for _ in 0..3 {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }
    assert_eq!(cx.update(|window, cx| window.focused(cx)).as_ref(), Some(&term), "landing took the terminal's focus");
    let _ = stop(cx);
}

#[gpui::test]
fn a_background_window_keeps_its_focus_empty(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(1, cx);
    let id = r.thread("Shown", cx);
    let _view = r.open(id, cx);
    cx.update(|window, _| window.activate_window()); // only the platform's active window can be deactivated
    cx.run_until_parked();
    // The user switched apps, and the focused element went away behind their back: landing waits for them.
    cx.deactivate_window();
    cx.update(|window, cx| window.blur(cx));
    for _ in 0..3 {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }
    assert_eq!(cx.update(|window, cx| window.focused(cx)), None, "landing moved the focus of a background window");
}
