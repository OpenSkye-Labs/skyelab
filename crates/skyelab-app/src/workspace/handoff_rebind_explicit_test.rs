//! #128: "Continue in Codex" on a folder bound to a Claude account, with no Codex account allowed there, never makes
//! rebinding the easy default. The dialog's primary button keeps the binding; rebinding is a plain button that names
//! the folder and the account; Enter and Escape write nothing.

use super::handoff_test::{bind, fake_codex, rebind_off, thread_count};
use crate::ui::test_support::tree;
use crate::workspace::CodexBin;
use crate::workspace::thread_extras::handoff::HandOffThread;
use crate::workspace::threads_test::{
    fixture, open_workspace, project_thread, setup, type_and_send, wait_done, wait_until,
};
use gpui::TestAppContext;
use skyelab_core::{AccountsConfig, Provider};

fn labels(cx: &mut gpui::VisualTestContext) -> Vec<String> {
    tree(cx)
        .iter()
        .filter(|s| s.role() == Some(gpui::accesskit::Role::Button))
        .filter_map(|s| s.label().map(str::to_owned))
        .collect()
}

#[gpui::test]
fn the_bind_dialog_keeps_by_default_and_names_the_rebind(cx: &mut TestAppContext) {
    setup(cx);
    cx.update(|cx| cx.set_global(CodexBin(fake_codex())));
    let f = fixture(true);
    bind(&f, Some("acme"));
    let (ws, cx) = open_workspace(&f, cx);
    // The only Codex account is off here, so the handoff asks.
    rebind_off(&f, &ws, Some("acme"), &["oai"], cx);
    let src = project_thread(&f, &ws, cx);
    type_and_send(&src, cx);
    wait_done(&src, cx);
    let src_id = src.read_with(cx, |t, _| t.thread.as_ref().expect("row").id);
    let project_id = src.read_with(cx, |t, _| t.project_id);
    let before_file = std::fs::read(&f.accounts_path).expect("accounts.toml");
    let before_threads = thread_count(&f, project_id);
    let before_items = src.read_with(cx, |t, _| t.items.len());
    let before_draft = src.read_with(cx, |t, cx| t.prompt.read(cx).value().to_string());

    let open = |cx: &mut gpui::VisualTestContext| {
        cx.dispatch_action(HandOffThread {
            id: src_id,
            to: Provider::Codex,
        });
        wait_until(cx, "the bind dialog", |cx| {
            cx.update(crate::ui::has_active_dialog)
        });
        cx.run_until_parked();
    };
    open(cx);
    let buttons = labels(cx);
    assert!(
        buttons.iter().any(|l| l == "Keep Acme Team (Claude)"),
        "NO_KEEP: a Keep button names the current account: {buttons:?}"
    );
    assert!(
        buttons.iter().any(|l| l == "Rebind demo to OpenAI (Codex)"),
        "NO_REBIND_LABEL: the rebind names the folder and the account: {buttons:?}"
    );
    assert!(
        !buttons.iter().any(|l| l.starts_with("Bind to")),
        "the old one-click label is gone: {buttons:?}"
    );
    assert!(
        cx.debug_bounds("handoff-keep").is_some(),
        "the Keep button is drawn"
    );

    // Enter does nothing; Escape closes. Neither writes the binding or starts a thread.
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(
        std::fs::read(&f.accounts_path).expect("accounts.toml"),
        before_file,
        "ENTER_REBOUND"
    );
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!cx.update(crate::ui::has_active_dialog), "Escape closes it");
    assert_eq!(
        std::fs::read(&f.accounts_path).expect("accounts.toml"),
        before_file,
        "ESCAPE_REBOUND"
    );

    // Keep closes it too, writing nothing.
    open(cx);
    let at = cx.debug_bounds("handoff-keep").expect("keep").center();
    cx.simulate_click(at, gpui::Modifiers::default());
    cx.run_until_parked();
    assert!(!cx.update(crate::ui::has_active_dialog), "Keep closes it");
    assert_eq!(
        std::fs::read(&f.accounts_path).expect("accounts.toml"),
        before_file,
        "KEEP_REBOUND"
    );
    assert_eq!(
        thread_count(&f, project_id),
        before_threads,
        "no new thread"
    );
    assert_eq!(
        src.read_with(cx, |t, _| t.items.len()),
        before_items,
        "no key reached the thread"
    );
    assert_eq!(
        src.read_with(cx, |t, cx| t.prompt.read(cx).value().to_string()),
        before_draft,
        "Enter didn't reach the composer"
    );

    // The rebind is still there for the user who means it, through the accounts file.
    open(cx);
    let at = cx
        .debug_bounds("handoff-account-oai")
        .expect("rebind")
        .center();
    cx.simulate_click(at, gpui::Modifiers::default());
    wait_until(cx, "the folder rebound", |_| {
        AccountsConfig::load(&f.accounts_path)
            .expect("load")
            .default_for(&f.project_dir)
            .is_some_and(|a| a.id == "oai")
    });
}
