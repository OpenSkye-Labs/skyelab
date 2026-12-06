//! Review findings on Providers, each run in an active window (Settings closes on focus-out only there).

use super::rig;
use crate::settings::SettingsEvent;
use gpui::{TestAppContext, VisualTestContext};

fn active(cx: &mut VisualTestContext) {
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
}

fn watch_closed(rig: &rig::Rig, cx: &mut VisualTestContext) -> std::rc::Rc<std::cell::Cell<bool>> {
    let closed = std::rc::Rc::new(std::cell::Cell::new(false));
    let seen = closed.clone();
    cx.update(|_, cx| {
        cx.subscribe(&rig.view, move |_, e: &SettingsEvent, _| {
            if matches!(e, SettingsEvent::Closed) {
                seen.set(true);
            }
        })
        .detach()
    });
    closed
}

fn tab_to(cx: &mut VisualTestContext, name: &str) -> bool {
    for _ in 0..40 {
        if rig::focused_name(cx).as_deref() == Some(name) {
            return true;
        }
        cx.simulate_keystrokes("tab");
        cx.run_until_parked();
    }
    false
}

#[gpui::test]
fn enter_on_the_row_while_editing_keeps_settings_open(cx: &mut TestAppContext) {
    let (rig, cx) = rig::open(&["one", "two"], 1200., 900., cx);
    active(cx);
    let closed = watch_closed(&rig, cx);
    rig::click(cx, "edit-one");
    assert!(tab_to(cx, "Acct one"), "Tab never reached the row");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(
        !closed.get(),
        "Enter on the row closed Settings and dropped the open edit"
    );
    assert!(
        rig::focused_name(cx).is_some(),
        "Enter on the row left the focus on nothing"
    );
}

#[gpui::test]
fn esc_in_the_edit_form_keeps_settings_open(cx: &mut TestAppContext) {
    let (rig, cx) = rig::open(&["one"], 1200., 900., cx);
    active(cx);
    let closed = watch_closed(&rig, cx);
    rig::click(cx, "edit-one");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!closed.get(), "Esc in the edit form closed Settings");
}

#[gpui::test]
fn a_cancelled_add_is_not_saved_by_the_save_shortcut(cx: &mut TestAppContext) {
    let (rig, cx) = rig::open(&["work"], 1200., 900., cx);
    active(cx);
    rig::click(cx, "providers-add");
    rig::click(cx, "add-provider-next");
    let label = rig.view.read_with(cx, |v, _| v.label_input.clone());
    label.update_in(cx, |s, window, cx| s.set_value("Team", window, cx));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    cx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-enter"
    } else {
        "ctrl-enter"
    });
    cx.run_until_parked();
    assert!(
        !rig::saved(&rig).accounts.iter().any(|a| a.id == "team"),
        "the save shortcut wrote the cancelled account"
    );
}

#[gpui::test]
fn the_provider_cards_take_the_keyboard(cx: &mut TestAppContext) {
    let (rig, cx) = rig::open(&["work"], 1200., 900., cx);
    active(cx);
    rig::click(cx, "providers-add");
    let mut seen = Vec::new();
    for _ in 0..12 {
        cx.simulate_keystrokes("tab");
        cx.run_until_parked();
        seen.extend(rig::focused_name(cx));
    }
    assert!(
        seen.iter().any(|n| n.starts_with("Codex")),
        "Tab never reaches a provider card: {seen:?}"
    );
    for _ in 0..12 {
        if rig::focused_name(cx).is_some_and(|n| n.starts_with("Codex")) {
            break;
        }
        cx.simulate_keystrokes("tab");
        cx.run_until_parked();
    }
    // A real press: GPUI's keyboard click fires on the key-up, and simulate_keystrokes sends only the down.
    let space = cx.update(|_, cx| {
        gpui::Keystroke::parse_with_os("space", cx.platform_info().os).expect("a plain key parses")
    });
    cx.simulate_event(gpui::KeyDownEvent {
        keystroke: space.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(gpui::KeyUpEvent { keystroke: space });
    cx.run_until_parked();
    assert_eq!(
        rig.view.read_with(cx, |v, _| v.provider),
        skyelab_core::Provider::Codex,
        "Space on the focused Codex card didn't pick it"
    );
}

#[gpui::test]
fn esc_gives_the_focus_back_to_the_plus_from_search(cx: &mut TestAppContext) {
    let (rig, cx) = rig::open(&["work"], 1200., 900., cx);
    active(cx);
    let search = rig.view.read_with(cx, |v, _| v.search_input.clone());
    search.update_in(cx, |s, window, cx| s.focus(window, cx));
    cx.run_until_parked();
    rig::click(cx, "providers-add");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(
        rig::focused_name(cx).as_deref(),
        Some("Add provider account"),
        "the focus went back somewhere other than the + that opened the dialog"
    );
}

#[gpui::test]
fn an_old_page_error_is_not_shown_as_the_dialogs(cx: &mut TestAppContext) {
    let (rig, cx) = rig::open(&["work"], 1200., 900., cx);
    rig.view
        .update(cx, |v, _| v.error = Some("an earlier remove failed".into()));
    rig.view
        .update_in(cx, |v, window, cx| v.open_add_dialog(window, cx));
    cx.run_until_parked();
    rig::click(cx, "add-provider-next");
    let label = rig.view.read_with(cx, |v, _| v.label_input.clone());
    label.update_in(cx, |s, window, cx| s.set_value("Bee", window, cx));
    rig::click(cx, "add-provider-next");
    let shown = rig::tree(cx)
        .iter()
        .any(|s| s.label() == Some("an earlier remove failed"));
    assert!(
        !shown,
        "the dialog shows an old page error as if its save had failed"
    );
}

/// A real key press: GPUI's keyboard click fires on the key-up, and simulate_keystrokes sends only the down.
fn press(cx: &mut VisualTestContext, key: &str) {
    let keystroke = cx.update(|_, cx| {
        gpui::Keystroke::parse_with_os(key, cx.platform_info().os).expect("a plain key parses")
    });
    cx.simulate_event(gpui::KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(gpui::KeyUpEvent { keystroke });
    cx.run_until_parked();
}

#[gpui::test]
fn next_and_back_by_keyboard_leave_the_focus_on_a_drawn_control(cx: &mut TestAppContext) {
    let (rig, cx) = rig::open(&["work"], 1200., 900., cx);
    active(cx);
    rig::click(cx, "providers-add");
    assert!(tab_to(cx, "Next"), "Tab never reached Next");
    press(cx, "enter");
    assert_eq!(
        rig::focused_name(cx).as_deref(),
        Some("Account name"),
        "Next to Account"
    );
    let label = rig.view.read_with(cx, |v, _| v.label_input.clone());
    label.update_in(cx, |s, window, cx| s.set_value("Team", window, cx));
    assert!(tab_to(cx, "Next"), "Tab never reached Next on Account");
    press(cx, "enter");
    assert_eq!(
        rig::focused_name(cx).as_deref(),
        Some("Account config folder"),
        "Next to Folders left the focus on the removed Next"
    );
    assert!(tab_to(cx, "Back"), "Tab never reached Back on Folders");
    press(cx, "enter");
    assert_eq!(
        rig::focused_name(cx).as_deref(),
        Some("Account name"),
        "Back to Account"
    );
    assert!(tab_to(cx, "Back"), "Tab never reached Back on Account");
    press(cx, "enter");
    assert!(
        rig::focused_name(cx).is_some(),
        "Back to Provider left the focus on the removed Back"
    );
}

#[gpui::test]
fn the_add_account_row_takes_the_keyboard(cx: &mut TestAppContext) {
    let (rig, cx) = rig::open(&["one"], 1200., 900., cx);
    active(cx);
    assert!(
        tab_to(cx, "Add account"),
        "Tab never reaches the list's Add account row"
    );
    press(cx, "space");
    assert_eq!(
        rig.view.read_with(cx, |v, _| v.add_step()),
        Some(super::AddStep::Provider),
        "Space on Add account didn't open the dialog"
    );
}
