//! Return and Space press a focused kit button in the workspace, as a click does. GPUI clicks on the key-up after an
//! unconsumed key-down on the same focus; the live check's key harness sends key-downs only, so this is the check.

use super::focus_rig::{four_turns, named, press, press_until, rig_with_threads};
use gpui::TestAppContext;

fn new_thread_by_key(key: &str, cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(3, cx);
    let _view = four_turns(&r, cx);
    cx.update(|window, _| window.activate_window());
    let shown = |cx: &mut gpui::VisualTestContext| r.ws.read_with(cx, |ws, _| ws.current_thread().map(|t| t.entity_id()));
    let before = shown(cx);
    press_until(cx, "shift-tab", |n| n == "New thread");
    press(cx, key);
    assert_ne!(shown(cx), before, "{key} on the focused New thread button opened no thread");
    assert_eq!(named(cx), "Message prompt", "{key}: the new thread's prompt has the keys");
}

#[gpui::test]
fn return_presses_the_focused_button(cx: &mut TestAppContext) {
    new_thread_by_key("enter", cx);
}

#[gpui::test]
fn space_presses_the_focused_button(cx: &mut TestAppContext) {
    new_thread_by_key("space", cx);
}
