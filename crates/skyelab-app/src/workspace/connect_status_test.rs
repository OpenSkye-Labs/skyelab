//! #124: the Connect dialog follows the client it made, where the user is looking: "Not connected yet", then (the
//! real CLI's first call) "Waiting for your approval" with Allow and Deny in the same dialog, then "Allowed". Read
//! without forcing a redraw, so the dialog must redraw itself when the client's state changes.

use super::connect_flow_test::{press, tree};
use super::outside_cli_test::run;
use super::outside_harness::open;
use super::outside_ui::open_connect;
use crate::ui::test_support::{dialogs, snapshots};
use gpui::{TestAppContext, VisualTestContext};
use skyelab_agent::mcp::cli;

/// The dialog's status line as last drawn (no refresh: the change must have drawn it).
fn status(cx: &mut VisualTestContext) -> Option<String> {
    cx.run_until_parked();
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.path().last() == Some(&"connect-status".into()))
        .and_then(|s| s.label().map(str::to_owned))
}

fn connect(o: &super::outside_harness::Outside, app: &str, cx: &mut VisualTestContext) {
    let path = o.ws.read_with(cx, |ws, _| ws.accounts_path.clone()).expect("the rig's accounts.toml");
    cx.update(|_, cx| cx.set_global(super::AccountsFile(path)));
    cx.update(open_connect);
    press(app, cx);
    press("work account", cx);
    press("Connect", cx);
}

#[gpui::test]
fn the_dialog_shows_not_connected_then_waiting_then_allowed(cx: &mut TestAppContext) {
    let (o, cx) = open("fake-claude.sh", cx);
    o.ws.update_in(cx, |ws, window, cx| {
        ws.open_settings_at(crate::settings::Section::ConnectedApps, window, cx)
    });
    connect(&o, "Terminal (skyelab CLI)", cx);
    let made = status(cx).expect("NO_STATUS: the dialog has no status line after Connect");
    assert!(made.starts_with("Not connected yet"), "NOT_CONNECTED: {made}");

    // The real CLI's first call (the bridge's initialize, through the orchestration socket).
    let (code, _, err) = run(&o, cx, &["project", "list", "--account", "work"]);
    assert_eq!(code, cli::exit::WAITING, "{err}");
    let waiting = status(cx).unwrap_or_default();
    assert!(waiting.starts_with("Waiting for your approval"), "WAITING: {waiting:?}");
    assert_eq!(
        dialogs(cx),
        ["Use SkyeLab in another app"],
        "REPLACED: the Connect dialog must stay and ask itself"
    );

    // Allow arms after ARM of wall time (an Instant, as the prompt's), then redraws itself.
    std::thread::sleep(super::outside_ui::ARM);
    cx.executor().advance_clock(super::outside_ui::ARM);
    press("Allow", cx);
    let allowed = status(cx).unwrap_or_default();
    assert!(allowed.starts_with("Allowed"), "ALLOWED: {allowed:?}");
    assert_eq!(dialogs(cx), ["Use SkyeLab in another app"], "the dialog stays to say so");
    let (code, _, err) = run(&o, cx, &["project", "list", "--account", "work"]);
    assert_eq!(code, cli::exit::OK, "{err}");
}

#[gpui::test]
fn cli_copy_button_names_a_command(cx: &mut TestAppContext) {
    let (o, cx) = open("fake-claude.sh", cx);
    o.ws.update_in(cx, |ws, window, cx| {
        ws.open_settings_at(crate::settings::Section::ConnectedApps, window, cx)
    });
    connect(&o, "Terminal (skyelab CLI)", cx);
    let names: Vec<String> = tree(cx).iter().filter_map(|s| s.label().map(str::to_owned)).collect();
    assert!(names.iter().any(|n| n == "Copy the command"), "COPY_COMMAND: {names:?}");
    assert!(names.iter().any(|n| n == "Command"), "SNIPPET_COMMAND: {names:?}");
    assert!(!names.iter().any(|n| n == "Copy the config"), "{names:?}");
}

/// #125/#124: the dialog's explanations are named text nodes, not bare strings a screen reader skips.
#[gpui::test]
fn the_dialogs_text_is_read_out(cx: &mut TestAppContext) {
    let (o, cx) = open("fake-claude.sh", cx);
    let path = o.ws.read_with(cx, |ws, _| ws.accounts_path.clone()).expect("accounts.toml");
    cx.update(|_, cx| cx.set_global(super::AccountsFile(path)));
    cx.update(open_connect);
    let read = |cx: &mut VisualTestContext| -> Vec<String> {
        tree(cx)
            .into_iter()
            .filter(|s| s.role() == Some(gpui::Role::Label))
            .filter_map(|s| s.label().map(str::to_owned))
            .collect()
    };
    let names = read(cx);
    assert!(names.iter().any(|n| n.starts_with("Which app, and the one account")), "INTRO: {names:?}");
    press("Claude Code", cx);
    press("work account", cx);
    press("Connect", cx);
    let names = read(cx);
    assert!(names.iter().any(|n| n.starts_with("Run this in a terminal")), "HOW: {names:?}");
    assert!(names.iter().any(|n| n.starts_with("Connected this app for")), "REMOVE_OLD: {names:?}");
}
