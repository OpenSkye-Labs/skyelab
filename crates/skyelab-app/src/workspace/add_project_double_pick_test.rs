//! Add project: a double-click or a held Enter on "Add <folder>" opens the account page and binds nothing; only a
//! fresh pick there binds.

use super::add_project_rig::{rig, shown, type_in};
use gpui::{
    KeyDownEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Role, TestAppContext,
};

const ACCOUNT_PAGE: [&str; 4] = ["WORK", "HOME", "Add account…", "Leave unbound"];

fn titles(cx: &mut gpui::VisualTestContext) -> Vec<String> {
    shown(cx).rows.into_iter().map(|r| r.1).collect()
}

#[gpui::test]
fn a_double_click_on_add_binds_nothing(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, |_, _| {});
    let app = rig.home.join("code/app");
    rig.open_add(cx);
    type_in("~/code/app", cx);
    let row = cx
        .update(|window, _| crate::ui::test_support::snapshots(window))
        .into_iter()
        .find(|s| s.role() == Some(Role::ListBoxOption) && s.label() == Some("Add ~/code/app"))
        .expect("the Add row is drawn");
    let position = row.bounds().center();
    cx.simulate_mouse_move(position, None, Modifiers::none());
    for click_count in 1..=2 {
        let (button, modifiers, first_mouse) = (MouseButton::Left, Modifiers::none(), false);
        cx.simulate_event(MouseDownEvent { button, position, modifiers, click_count, first_mouse });
        cx.simulate_event(MouseUpEvent { button, position, modifiers, click_count });
        cx.run_until_parked();
    }
    assert_eq!(titles(cx), ACCOUNT_PAGE, "the first click opened the account page");
    assert_eq!(rig.bound_to(&app), None, "BOUND_BY_A_DOUBLE_CLICK");
}

#[gpui::test]
fn a_held_enter_on_add_binds_nothing(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, |_, _| {});
    let app = rig.home.join("code/app");
    rig.open_add(cx);
    type_in("~/code/app", cx);
    assert_eq!(shown(cx).rows[0].1, "Add ~/code/app");
    for is_held in [false, true, true] {
        let keystroke = Keystroke::parse("enter").expect("a key");
        cx.simulate_event(KeyDownEvent { keystroke, is_held, prefer_character_input: false });
        cx.run_until_parked();
    }
    assert_eq!(titles(cx), ACCOUNT_PAGE, "the first Enter opened the account page");
    assert_eq!(rig.bound_to(&app), None, "BOUND_BY_A_HELD_ENTER");
}
