//! Keys typed while the closed tools sheet still slides out go to the page: it covers nothing then.

use super::focus_rig::{four_turns, resize, rig_with_threads, settle_sheet};
use super::layout::ToggleRightPanel;
use gpui::TestAppContext;

#[gpui::test]
fn typing_right_after_esc_closes_the_sheet_reaches_the_prompt(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(1, cx);
    let view = four_turns(&r, cx);
    resize(&r, 900., 800., cx);
    cx.dispatch_action(ToggleRightPanel);
    cx.run_until_parked();
    settle_sheet(cx);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!r.ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_overlay()), "precondition: Esc closed the sheet");
    view.update_in(cx, |v, window, cx| {
        v.prompt.update(cx, |p, cx| p.set_value("", window, cx));
        v.focus_prompt(window, cx);
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("x");
    cx.run_until_parked();
    let text = view.read_with(cx, |v, cx| v.prompt.read(cx).value().to_string());
    assert_eq!(text, "x", "SWALLOWED_DURING_SHEET_CLOSE");
}
