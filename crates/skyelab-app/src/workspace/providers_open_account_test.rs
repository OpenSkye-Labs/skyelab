//! Acceptance (criterion 10): what is about one account opens Settings → Providers with that account selected; what
//! offers to add one opens Providers with the add dialog open.

use super::threads_test::{fixture, open_workspace, setup};
use super::{AddProviderAccount, OpenUsage, ShowProviderAccount};
use crate::settings::providers::AddStep;
use gpui::{TestAppContext, VisualTestContext};
use skyelab_core::{Account, AccountsConfig, Provider};

fn selected(ws: &gpui::Entity<super::Workspace>, cx: &mut VisualTestContext) -> Option<String> {
    ws.read_with(cx, |ws, cx| ws.settings.as_ref().and_then(|s| s.read(cx).selected_account_id()))
}

fn adding(ws: &gpui::Entity<super::Workspace>, cx: &mut VisualTestContext) -> bool {
    let step = ws.read_with(cx, |ws, cx| ws.settings.as_ref().and_then(|s| s.read(cx).add_step()));
    let open = cx.update(crate::ui::has_active_dialog);
    step == Some(AddStep::Provider) && open
}

fn click_named(cx: &mut VisualTestContext, name: &str) {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let node = cx
        .update(|window, _| crate::ui::test_support::snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some(name))
        .unwrap_or_else(|| panic!("{name:?} isn't drawn"));
    cx.simulate_click(node.bounds().center(), gpui::Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn show_selects_the_account_and_add_opens_the_dialog(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(false);
    let mut config = AccountsConfig::load(&f.accounts_path).expect("load");
    config
        .add_account(Account {
            id: "b".into(),
            label: "Bee".into(),
            provider: Provider::Claude,
            config_dir: f.accounts_path.with_file_name(".claude-b"),
            gh_config_dir: None,
            ssh_agent: false,
        })
        .expect("add b");
    config.save(&f.accounts_path).expect("save");
    let (ws, cx) = open_workspace(&f, cx);
    cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(900.)));
    cx.dispatch_action(ShowProviderAccount { id: "b".into() });
    cx.run_until_parked();
    assert_eq!(selected(&ws, cx).as_deref(), Some("b"), "Show didn't select b");
    ws.update_in(cx, |ws, window, cx| ws.close_settings(window, cx));
    cx.run_until_parked();
    // Active, as a user's window is: Settings closes when the focus leaves it only while the window is active, and
    // the dialog takes the focus (live check, 2026-12-06).
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    assert!(cx.update(|window, _| window.is_window_active()), "the test window didn't activate");
    // Settings open and holding the focus first, as when + is pressed on the page.
    cx.dispatch_action(super::OpenSettingsSection {
        section: crate::settings::Section::Accounts,
    });
    cx.run_until_parked();
    let settings = ws
        .read_with(cx, |ws, _| ws.settings.clone())
        .expect("settings");
    let held = cx.update(|window, cx| {
        gpui::Focusable::focus_handle(settings.read(cx), cx).contains_focused(window, cx)
    });
    assert!(held, "Settings doesn't hold the focus");
    cx.dispatch_action(AddProviderAccount);
    cx.run_until_parked();
    assert!(adding(&ws, cx), "AddProviderAccount didn't open the add dialog");
    assert!(
        ws.read_with(cx, |ws, _| ws.settings_open),
        "opening the add dialog closed Settings under it"
    );
    cx.update(crate::ui::close_dialog);
    ws.update_in(cx, |ws, window, cx| ws.close_settings(window, cx));
    cx.run_until_parked();
    // The add-project picker's "Add account…".
    let page = ws.update_in(cx, |ws, _, cx| {
        let weak = cx.weak_entity();
        super::add_project::bind_page(
            weak,
            &ws.config,
            super::add_project::Target::Folder(f.project_dir.clone()),
            None,
        )
    });
    let entry = page
        .entries
        .iter()
        .find(|e| e.label.as_ref() == "Add account…")
        .expect("the picker offers Add account…");
    let run = entry.run.clone();
    cx.update(|window, cx| run(window, cx));
    cx.run_until_parked();
    assert!(adding(&ws, cx), "the picker's Add account… didn't open the add dialog");
}

#[gpui::test]
fn the_usage_empty_state_opens_the_add_dialog(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(false);
    AccountsConfig::default().save(&f.accounts_path).expect("empty");
    let (ws, cx) = open_workspace(&f, cx);
    cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(900.)));
    cx.dispatch_action(OpenUsage);
    cx.run_until_parked();
    click_named(cx, "Add account");
    assert!(adding(&ws, cx), "Usage's Add account didn't open the add dialog");
}

#[cfg(unix)] // the fake agent is a shell script
#[gpui::test]
fn the_signed_out_banner_shows_its_own_account(cx: &mut TestAppContext) {
    use super::claude_folded_turns_test::{one_view, wait_until};
    let bin = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, Provider::Claude, bin, None);
    let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = asked.clone();
    cx.update(|_, cx| {
        cx.on_action(move |a: &ShowProviderAccount, _| seen.borrow_mut().push(a.id.clone()));
    });
    one.view
        .update_in(cx, |v, window, cx| v.submit_remote("login", window, cx))
        .expect("sent");
    wait_until(cx, "the failed turn", |cx| {
        one.view.read_with(cx, |v, _| v.shown_failure().is_some())
    });
    cx.run_until_parked();
    let account = one
        .view
        .read_with(cx, |v, _| v.thread.as_ref().map(|t| t.account_id.clone()))
        .expect("a thread");
    click_named(cx, "Open Settings");
    assert_eq!(*asked.borrow(), vec![account], "Open Settings didn't show the thread's account");
}
