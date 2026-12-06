//! Acceptance (criterion 4): the detail pane is the selected account's: header with Remove, its sign-in with Log in,
//! its folders, and Edit opening the form in place; Remove selects the row that took its place.

use super::rig;
use crate::settings::RemoveAccount;
use crate::ui::Variant;
use crate::workspace::login_status::Status;
use gpui::TestAppContext;

#[gpui::test]
fn the_detail_shows_only_the_selected_accounts_controls(cx: &mut TestAppContext) {
    let (rig, cx) = rig::open(&["one", "two"], 1200., 900., cx);
    rig::set_login(&rig, "one", Status::SignedOut, cx);
    rig::set_login(&rig, "two", Status::SignedIn(None), cx);
    let detail = rig::bounds(cx, "providers-detail");
    for sel in ["claude-login-one", "edit-one", "remove-account-one"] {
        let b = rig::bounds(cx, sel);
        assert!(
            detail.contains(&b.center()),
            "{sel} isn't in the detail pane"
        );
    }
    for sel in ["claude-login-two", "edit-two", "remove-account-two"] {
        assert!(
            cx.debug_bounds(sel).is_none(),
            "{sel} drawn for an unselected account"
        );
    }
    let tree = rig::tree(cx);
    let folder = tree
        .iter()
        .find(|s| {
            s.label()
                .is_some_and(|l| l.starts_with("Copy path:") && l.ends_with(".claude-one"))
        })
        .expect("the config folder shows with its copy button");
    assert!(
        detail.contains(&folder.bounds().center()),
        "the folder isn't in the detail pane"
    );
    assert!(rig::named(&tree, "Log in: Acct one").is_some());
    assert!(rig::named(&tree, "Remove account Acct one").is_some());
    let variant = |cx: &mut gpui::VisualTestContext| {
        rig.view.read_with(cx, |v, cx| v.detail_login_variant(cx))
    };
    assert_eq!(
        variant(cx),
        Some(Variant::Primary),
        "signed out: primary Log in"
    );
    rig::click(cx, "providers-row-two");
    assert_eq!(
        variant(cx),
        Some(Variant::Outline),
        "signed in: outline Log in again"
    );
    assert!(rig::named(&rig::tree(cx), "Log in again: Acct two").is_some());
}

#[gpui::test]
fn edit_opens_the_form_in_the_pane_and_save_writes_it(cx: &mut TestAppContext) {
    let (rig, cx) = rig::open(&["one", "two"], 1200., 900., cx);
    rig::click(cx, "edit-one");
    let detail = rig::bounds(cx, "providers-detail");
    let form = rig::bounds(cx, "account-form");
    assert!(
        detail.contains(&form.center()),
        "the edit form opens in the detail pane"
    );
    let label = rig.view.read_with(cx, |v, _| v.label_input.clone());
    label.update_in(cx, |s, window, cx| s.set_value("Renamed", window, cx));
    rig::click_named(cx, "Save");
    assert_eq!(rig::saved(&rig).accounts[0].label, "Renamed");
    assert!(
        cx.debug_bounds("account-form").is_none(),
        "Save goes back to the detail view"
    );
    // Esc in an edit closes the edit, not Settings.
    rig::click(cx, "edit-one");
    let closed = std::rc::Rc::new(std::cell::Cell::new(false));
    let seen = closed.clone();
    let _sub = cx.update(|_, cx| {
        cx.subscribe(
            &rig.view,
            move |_, e: &crate::settings::SettingsEvent, _| {
                if matches!(e, crate::settings::SettingsEvent::Closed) {
                    seen.set(true);
                }
            },
        )
    });
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(cx.debug_bounds("account-form").is_none());
    assert!(!closed.get(), "Esc in the edit closed Settings");
}

#[gpui::test]
fn remove_selects_the_row_that_took_its_place(cx: &mut TestAppContext) {
    let (rig, cx) = rig::open(&["one", "two", "three"], 1200., 900., cx);
    let remove = |id: &str, cx: &mut gpui::VisualTestContext| {
        let id = id.to_owned();
        rig.view.update_in(cx, |v, window, cx| {
            v.select_account(&id, window, cx);
            v.remove_account(&RemoveAccount { id: id.clone() }, window, cx)
        });
        cx.run_until_parked();
        rig.view.read_with(cx, |v, _| v.selected_account_id())
    };
    assert_eq!(
        remove("two", cx).as_deref(),
        Some("three"),
        "the next row moved up"
    );
    assert_eq!(
        remove("three", cx).as_deref(),
        Some("one"),
        "the last row: the new last"
    );
    assert_eq!(remove("one", cx), None);
    assert!(
        cx.debug_bounds("providers-empty").is_some(),
        "no account left: the empty state"
    );
}
