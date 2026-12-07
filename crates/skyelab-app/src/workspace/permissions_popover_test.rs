//! #310: the permissions chip opens T3's popover (a heading, the modes as named icons, the picked mode's name and
//! what it does); a click on a mode picks it and closes the popover, and the keyboard lands on the picked mode,
//! moves with the arrows and picks with Enter.

use super::composer_layout_test::{button, node};
use super::worktree_thread_test::{fixture, open_thread};
use crate::ui::test_support::snapshots;
use gpui::accesskit::Role;
use gpui::{Modifiers, TestAppContext, VisualTestContext};
use skyelab_agent::Mode;

fn click_on(cx: &mut VisualTestContext, at: gpui::Point<gpui::Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

/// The segments' names, left to right.
fn segments(cx: &mut VisualTestContext) -> Vec<String> {
    let mut found: Vec<_> = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .filter(|s| s.visible() && s.role() == Some(Role::RadioButton))
        .collect();
    found.sort_by(|a, b| f32::from(a.bounds().left()).total_cmp(&f32::from(b.bounds().left())));
    found
        .iter()
        .filter_map(|s| s.label().map(str::to_owned))
        .collect()
}

fn press(key: &str, cx: &mut VisualTestContext) {
    let stroke = cx.update(|_, cx| {
        gpui::Keystroke::parse_with_os(key, cx.platform_info().os).expect("a plain key parses")
    });
    cx.simulate_event(gpui::KeyDownEvent {
        keystroke: stroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(gpui::KeyUpEvent { keystroke: stroke });
    cx.run_until_parked();
}

#[gpui::test]
fn a_click_on_a_mode_picks_it_and_closes(cx: &mut TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread(&f, cx);
    cx.run_until_parked();
    let chip = button(cx, "Permissions: Ask");
    click_on(cx, chip.bounds().center());
    assert!(
        cx.debug_bounds("permission-popover").is_some(),
        "NO_POPOVER: the chip opened nothing"
    );
    assert_eq!(
        segments(cx),
        ["Ask", "Plan", "Accept edits", "Full access"],
        "four named modes"
    );
    let plan = node(cx, "Plan segment", |s| {
        s.role() == Some(Role::RadioButton) && s.label() == Some("Plan")
    });
    click_on(cx, plan.bounds().center());
    assert_eq!(thread.read_with(cx, |t, _| t.mode), Mode::Plan);
    assert!(
        cx.debug_bounds("permission-popover").is_none(),
        "a pick closes the popover"
    );
    button(cx, "Permissions: Plan");
}

#[gpui::test]
fn the_keyboard_lands_on_the_mode_moves_and_picks(cx: &mut TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread(&f, cx);
    cx.run_until_parked();
    let chip = button(cx, "Permissions: Ask");
    click_on(cx, chip.bounds().center());
    let focused = cx.update(|window, _| crate::ui::test_support::focused_node(window));
    assert_eq!(
        focused.as_ref().and_then(|n| n.label().map(str::to_owned)),
        Some("Ask".to_owned()),
        "the popover opens on the picked mode"
    );
    press("right", cx);
    press("right", cx);
    assert_eq!(thread.read_with(cx, |t, _| t.mode), Mode::Default, "arrows only move");
    press("enter", cx);
    assert_eq!(thread.read_with(cx, |t, _| t.mode), Mode::AcceptEdits);
    assert!(cx.debug_bounds("permission-popover").is_none(), "Enter closes it");
    // Space picks too, from the mode the popover reopens on.
    let chip = button(cx, "Permissions: Accept edits");
    click_on(cx, chip.bounds().center());
    press("left", cx);
    press("space", cx);
    assert_eq!(thread.read_with(cx, |t, _| t.mode), Mode::Plan);
}
