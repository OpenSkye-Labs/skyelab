//! Acceptance (criterion 6): the account list is one roving Tab stop; Up and Down move the selection and the detail
//! follows; Enter (or Right) goes to the selected account's Log in, never to Remove.

use super::rig;
use gpui::TestAppContext;

fn is_row(name: &str) -> bool {
    name.starts_with("Acct ")
}

/// Tabs until a row has the focus, at most 60 times; returns its name.
fn tab_to_row(cx: &mut gpui::VisualTestContext) -> String {
    for _ in 0..60 {
        if let Some(n) = rig::focused_name(cx).filter(|n| is_row(n)) {
            return n;
        }
        cx.simulate_keystrokes("tab");
        cx.run_until_parked();
    }
    panic!("Tab never reached an account row");
}

#[gpui::test]
fn the_list_is_one_stop_and_arrows_move_the_selection(cx: &mut TestAppContext) {
    let (rig, cx) = rig::open(&["one", "two", "three"], 1200., 900., cx);
    assert_eq!(tab_to_row(cx), "Acct one", "Tab enters on the selected row");
    cx.simulate_keystrokes("tab");
    cx.run_until_parked();
    let after = rig::focused_name(cx).unwrap_or_default();
    assert!(
        !is_row(&after),
        "a second Tab stayed in the list: {after:?}"
    );
    cx.simulate_keystrokes("shift-tab");
    cx.run_until_parked();
    assert_eq!(rig::focused_name(cx).as_deref(), Some("Acct one"));
    cx.simulate_keystrokes("down");
    cx.run_until_parked();
    assert_eq!(rig::focused_name(cx).as_deref(), Some("Acct two"));
    assert_eq!(
        rig.view
            .read_with(cx, |v, _| v.selected_account_id())
            .as_deref(),
        Some("two")
    );
    cx.simulate_keystrokes("down down up");
    cx.run_until_parked();
    assert_eq!(
        rig::focused_name(cx).as_deref(),
        Some("Acct two"),
        "down past the end stays on the last row"
    );
    cx.simulate_keystrokes("tab shift-tab");
    cx.run_until_parked();
    assert_eq!(
        rig::focused_name(cx).as_deref(),
        Some("Acct two"),
        "Tab comes back on the selected row"
    );
}

#[gpui::test]
fn enter_goes_to_log_in_never_remove(cx: &mut TestAppContext) {
    let (_rig, cx) = rig::open(&["one", "two"], 1200., 900., cx);
    tab_to_row(cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let at = rig::focused_name(cx).unwrap_or_default();
    assert!(
        at.starts_with("Log in") && at.ends_with("Acct one"),
        "Enter landed on {at:?}"
    );
    cx.simulate_keystrokes("shift-tab");
    cx.run_until_parked();
    tab_to_row(cx);
    cx.simulate_keystrokes("right");
    cx.run_until_parked();
    let at = rig::focused_name(cx).unwrap_or_default();
    assert!(at.starts_with("Log in"), "Right landed on {at:?}");
    tab_to_row(cx);
    cx.simulate_keystrokes("tab");
    cx.run_until_parked();
    let at = rig::focused_name(cx).unwrap_or_default();
    assert!(
        !at.starts_with("Remove"),
        "one Tab from the list landed on {at:?}"
    );
}
