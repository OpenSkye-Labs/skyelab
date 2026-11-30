//! Acceptance (#72): the Connect an app dialog labels its two rows, marks a signed-out account, and offers only the
//! accounts the chosen app can use; a mismatched connect is refused even when dispatched directly.

use super::outside_harness::open;
use super::outside_mcp::{OutsideLive, lock_clients};
use super::outside_ui::{ConnectOutsideApp, OutsideError, open_connect};
use super::*;
use crate::ui::test_support::{ElementSnapshot, snapshots};
use crate::workspace::login_status::{LoginStatus, Status};
use gpui::{TestAppContext, VisualTestContext};
use skyelab_core::outside_clients::Kind;
use skyelab_core::{Account, Provider};

/// The App row: the parent of its "Claude Code" choice (the test snapshot names choices, not their groups).
fn app_row(snaps: &[ElementSnapshot]) -> Vec<gpui::ElementId> {
    let radio = snaps
        .iter()
        .find(|s| {
            s.label() == Some("Claude Code")
                && s.visible()
                && s.role() == Some(gpui::accesskit::Role::RadioButton)
        })
        .expect("the App row's Claude Code choice");
    radio.path()[..radio.path().len() - 1].to_vec()
}

/// The account choices, in order, and which of them read as picked.
fn choices(cx: &mut VisualTestContext) -> (Vec<String>, Vec<String>) {
    let snaps = cx.update(|window, _| snapshots(window));
    // Every choice outside the App row is an account (the dialog has no other radio buttons).
    let app = app_row(&snaps);
    let radios: Vec<_> = snaps
        .iter()
        .filter(|s| {
            s.visible()
                && s.role() == Some(gpui::accesskit::Role::RadioButton)
                && !s.path().starts_with(&app)
        })
        .collect();
    let names = |only_picked: bool| {
        radios
            .iter()
            .filter(|s| !only_picked || s.checked() == Some(true))
            .filter_map(|s| s.label().map(str::to_owned))
            .collect()
    };
    (names(false), names(true))
}

/// The offered accounts, sorted (the snapshot's order isn't the drawn order).
fn offered(cx: &mut VisualTestContext) -> Vec<String> {
    let mut names = choices(cx).0;
    names.sort();
    names
}

fn picked(cx: &mut VisualTestContext) -> Vec<String> {
    choices(cx).1
}

fn connect_disabled(cx: &mut VisualTestContext) -> Option<bool> {
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some("Connect") && s.visible())
        .and_then(|s| s.disabled())
}

/// `text`'s width at the window's text size, for "the label is drawn with its word".
fn word_width(text: &str, cx: &mut VisualTestContext) -> gpui::Pixels {
    let text = text.to_owned();
    cx.update(|window, _| {
        let style = window.text_style();
        let run = style.to_run(text.len());
        window
            .text_system()
            .shape_line(
                text.into(),
                style.font_size.to_pixels(window.rem_size()),
                &[run],
                None,
            )
            .width
    })
}

fn clients(cx: &mut VisualTestContext) -> usize {
    cx.update(|_, cx| {
        cx.try_global::<OutsideLive>()
            .map_or(0, |l| lock_clients(&l.clients).clients.len())
    })
}

fn press(name: &str, cx: &mut VisualTestContext) {
    let snaps = cx.update(|window, _| snapshots(window));
    let node = snaps
        .iter()
        .find(|s| s.label() == Some(name) && s.visible())
        .unwrap_or_else(|| panic!("no `{name}` on screen"));
    cx.simulate_click(node.bounds().center(), gpui::Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn the_connect_dialog_labels_rows_marks_sign_in_and_matches_the_provider(cx: &mut TestAppContext) {
    let (o, cx) = open("fake-claude.sh", cx);
    // The rig's "work account" and "me account" are Claude; add a Codex one, and say "me" is signed out.
    let path =
        o.ws.read_with(cx, |ws, _| ws.accounts_path.clone())
            .expect("the rig's accounts.toml");
    // The app sets this at launch; the dialog reads the accounts from it.
    cx.update(|_, cx| cx.set_global(AccountsFile(path.clone())));
    let mut config = AccountsConfig::load(&path).expect("load");
    config
        .add_account(Account {
            id: "cx".into(),
            label: "Codex box".into(),
            config_dir: path.with_file_name(".codex-cx"),
            provider: Provider::Codex,
            gh_config_dir: None,
            ssh_agent: false,
        })
        .expect("codex account");
    config.save(&path).expect("save");
    let me = config
        .accounts
        .iter()
        .find(|a| a.id == "me")
        .expect("me")
        .clone();
    cx.update(|_, cx| {
        LoginStatus::shared(cx).update(cx, |l, _| l.set_for_test(&me, Status::SignedOut))
    });

    cx.update(open_connect);
    cx.run_until_parked();

    let app_label = cx
        .debug_bounds("outside-kind-label")
        .expect("UNLABELED: no visible \"App\" label");
    let account_label = cx
        .debug_bounds("outside-account-label")
        .expect("UNLABELED: no visible \"Account\" label");
    assert!(
        app_label.top() < account_label.top(),
        "App's label comes first"
    );
    // Drawn with their words, at the dialog's text size or a smaller label size (not an empty box).
    assert!(
        app_label.size.width + gpui::px(1.) >= word_width("App", cx) * 0.75,
        "EMPTY_LABEL: {app_label:?}"
    );
    assert!(
        account_label.size.width + gpui::px(1.) >= word_width("Account", cx) * 0.75,
        "EMPTY_LABEL: {account_label:?}"
    );

    // Claude Code (the default): the two Claude accounts only, the signed-out one marked.
    assert_eq!(
        offered(cx),
        vec![
            "me account · Not signed in".to_owned(),
            "work account".to_owned()
        ],
        "CLAUDE_CODE_CHOICES"
    );

    // Pick a Claude account, then switch to Codex: only the Codex account, and the pick is cleared.
    press("work account", cx);
    press("Codex", cx);
    assert_eq!(offered(cx), vec!["Codex box".to_owned()], "CODEX_CHOICES");
    assert!(
        picked(cx).is_empty(),
        "STALE_PICK: {:?} picked without a click",
        picked(cx)
    );
    assert_eq!(
        connect_disabled(cx),
        Some(true),
        "STALE_PICK: Connect is enabled with no account picked"
    );

    press("Other", cx);
    assert_eq!(
        offered(cx),
        vec![
            "Codex box".to_owned(),
            "me account · Not signed in".to_owned(),
            "work account".to_owned()
        ],
        "OTHER_CHOICES"
    );
    assert!(
        picked(cx).is_empty(),
        "HIDDEN_PICK: the Claude Code pick came back: {:?}",
        picked(cx)
    );

    // A mismatched connect never makes a client, even dispatched directly.
    let before = clients(cx);
    cx.update(|window, cx| {
        crate::workspace::dispatch(
            Box::new(ConnectOutsideApp {
                kind: Kind::ClaudeCode,
                account: "cx".into(),
            }),
            window,
            cx,
        )
    });
    cx.run_until_parked();
    assert_eq!(
        clients(cx),
        before,
        "MISMATCH_MADE: Claude Code was connected to a Codex account"
    );
    let error = cx.update(|_, cx| cx.try_global::<OutsideError>().and_then(|e| e.0.clone()));
    assert!(error.is_some(), "MISMATCH_SILENT: the refusal isn't shown");
}
