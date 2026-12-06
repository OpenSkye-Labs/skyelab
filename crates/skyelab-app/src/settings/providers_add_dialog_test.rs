//! Acceptance (criterion 7): "Add provider account" is a dialog in steps (Provider, Account, Folders) like T3's Add
//! provider: Next checks the name and id, Back keeps what was typed, Add writes accounts.toml and selects the new
//! account, "Add and log in" also logs it in, it never overwrites an account being edited, and Esc closes only it.

use super::{AddStep, rig};
use crate::settings::SettingsEvent;
use gpui::{TestAppContext, VisualTestContext};
use skyelab_core::Provider;

fn dialog_open(cx: &mut VisualTestContext) -> bool {
    cx.update(crate::ui::has_active_dialog)
}

fn step(rig: &rig::Rig, cx: &mut VisualTestContext) -> Option<AddStep> {
    rig.view.read_with(cx, |v, _| v.add_step())
}

fn type_in(rig: &rig::Rig, which: &str, text: &str, cx: &mut VisualTestContext) {
    let input = rig.view.read_with(cx, |v, _| match which {
        "name" => v.label_input.clone(),
        _ => v.id_input.clone(),
    });
    let text = text.to_owned();
    input.update_in(cx, |s, window, cx| s.set_value(text, window, cx));
    cx.run_until_parked();
}

/// Opens the dialog from the header `+` and walks to Folders with `name`, adding it with `button`.
fn add(rig: &rig::Rig, name: &str, button: &'static str, cx: &mut VisualTestContext) {
    rig::click(cx, "providers-add");
    assert!(dialog_open(cx), "the header + opens the dialog");
    rig::click(cx, "add-provider-next");
    type_in(rig, "name", name, cx);
    rig::click(cx, "add-provider-next");
    assert_eq!(step(rig, cx), Some(AddStep::Folders));
    rig::click(cx, button);
}

#[gpui::test]
fn steps_check_the_name_and_id_and_back_keeps_them(cx: &mut TestAppContext) {
    let (rig, cx) = rig::open(&["claude-pf", "work"], 1200., 900., cx);
    rig::click(cx, "providers-add");
    assert!(dialog_open(cx));
    assert_eq!(step(&rig, cx), Some(AddStep::Provider));
    rig::click(cx, "provider-pick-Codex");
    rig::click(cx, "add-provider-next");
    assert_eq!(step(&rig, cx), Some(AddStep::Account));
    let stays = |why: &str, rig: &rig::Rig, cx: &mut VisualTestContext| {
        rig::click(cx, "add-provider-next");
        assert_eq!(
            step(rig, cx),
            Some(AddStep::Account),
            "Next went on with {why}"
        );
        assert!(
            cx.debug_bounds("add-provider-error").is_some(),
            "no error shown for {why}"
        );
    };
    stays("an empty name", &rig, cx);
    type_in(&rig, "name", "Claude PF", cx);
    stays("a derived id that is taken", &rig, cx);
    type_in(&rig, "name", "Team", cx);
    type_in(&rig, "id", "Bad Id!", cx);
    stays("an id that isn't a slug", &rig, cx);
    type_in(&rig, "id", "", cx);
    rig::click(cx, "add-provider-next");
    assert_eq!(step(&rig, cx), Some(AddStep::Folders));
    rig::click(cx, "add-provider-back");
    assert_eq!(step(&rig, cx), Some(AddStep::Account));
    assert_eq!(
        rig.view
            .read_with(cx, |v, cx| v.label_input.read(cx).value().to_string()),
        "Team"
    );
    rig::click(cx, "add-provider-next");
    rig::click(cx, "add-provider-add");
    let saved = rig::saved(&rig);
    let team = saved
        .accounts
        .iter()
        .find(|a| a.id == "team")
        .expect("team added");
    assert_eq!(team.provider, Provider::Codex);
    let home = dirs::home_dir().expect("home");
    assert_eq!(
        Some(team.config_dir.clone()),
        skyelab_core::onboarding::default_config_dir(&home, Provider::Codex, "team"),
        "a blank folder takes the default"
    );
    assert!(!dialog_open(cx), "Add closes the dialog");
    assert_eq!(
        rig.view
            .read_with(cx, |v, _| v.selected_account_id())
            .as_deref(),
        Some("team")
    );
}

#[gpui::test]
fn add_and_log_in_logs_the_new_account_in(cx: &mut TestAppContext) {
    let (rig, cx) = rig::open(&["work"], 1200., 900., cx);
    let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = asked.clone();
    let _sub = cx.update(|_, cx| {
        cx.subscribe(&rig.view, move |_, e: &SettingsEvent, _| {
            if let SettingsEvent::AgentLogin { id } = e {
                seen.borrow_mut().push(id.clone());
            }
        })
    });
    add(&rig, "Other", "add-provider-add-login", cx);
    assert!(rig::saved(&rig).accounts.iter().any(|a| a.id == "other"));
    assert_eq!(*asked.borrow(), vec!["other".to_string()]);
}

#[gpui::test]
fn adding_while_editing_never_overwrites_the_edited_account(cx: &mut TestAppContext) {
    let (rig, cx) = rig::open(&["work"], 1200., 900., cx);
    rig::click(cx, "edit-work");
    type_in(&rig, "name", "Half typed", cx);
    add(&rig, "Bee", "add-provider-add", cx);
    let saved = rig::saved(&rig);
    let work = saved
        .accounts
        .iter()
        .find(|a| a.id == "work")
        .expect("work kept");
    assert_eq!(work.label, "Acct work", "the open edit was saved over");
    assert!(
        saved.accounts.iter().any(|a| a.id == "bee"),
        "Bee wasn't added"
    );
}

#[gpui::test]
fn esc_closes_only_the_dialog_and_returns_focus(cx: &mut TestAppContext) {
    let (rig, cx) = rig::open(&["work"], 1200., 900., cx);
    let before = std::fs::read_to_string(&rig.path).expect("read");
    let closed = std::rc::Rc::new(std::cell::Cell::new(false));
    let seen = closed.clone();
    let _sub = cx.update(|_, cx| {
        cx.subscribe(&rig.view, move |_, e: &SettingsEvent, _| {
            if matches!(e, SettingsEvent::Closed) {
                seen.set(true);
            }
        })
    });
    rig::click(cx, "providers-add");
    rig::click(cx, "add-provider-next");
    // Typed keys reach the dialog's field: Settings' modal guard doesn't take them.
    rig::click(cx, "add-provider-name");
    cx.simulate_keystrokes("h i");
    cx.run_until_parked();
    assert_eq!(
        rig.view
            .read_with(cx, |v, cx| v.label_input.read(cx).value().to_string()),
        "hi"
    );
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!dialog_open(cx), "Esc didn't close the dialog");
    assert_eq!(step(&rig, cx), None);
    assert!(!closed.get(), "Esc closed Settings too");
    assert_eq!(
        std::fs::read_to_string(&rig.path).expect("read"),
        before,
        "Esc wrote"
    );
    assert_eq!(
        rig::focused_name(cx).as_deref(),
        Some("Add provider account"),
        "the focus didn't go back to the + that opened the dialog"
    );
}

#[gpui::test]
fn a_failed_save_shows_in_the_dialog_and_keeps_it_open(cx: &mut TestAppContext) {
    let (rig, cx) = rig::open(&["work"], 1200., 900., cx);
    rig.view.update(cx, |v, _| {
        v.locked = Some("accounts.toml couldn't be read".into())
    });
    add(&rig, "Bee", "add-provider-add", cx);
    assert!(
        dialog_open(cx),
        "a failed save closed the dialog, hiding why"
    );
    let why = rig::tree(cx)
        .into_iter()
        .find(|s| s.label() == Some("accounts.toml couldn't be read"));
    assert!(why.is_some(), "the dialog doesn't say why the save failed");
    assert!(!rig::saved(&rig).accounts.iter().any(|a| a.id == "bee"));
}
