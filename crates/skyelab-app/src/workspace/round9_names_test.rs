//! Acceptance (#175): the buttons that shared a name (the dock menus, the drawer's close, an account's edit) each
//! have a name of their own on the thread page (terminal drawer and tools panel open) and on Settings → Providers.

use super::worktree_thread_test::{fixture, open_thread, wait_until};
use super::*;
use crate::settings::Section;
use crate::ui::dock::DockPlacement;
use crate::ui::test_support::snapshots;
use gpui::VisualTestContext;
use gpui::accesskit::Role;

/// Visible buttons whose name starts with one of `prefixes`, as (name) in draw order.
fn buttons(cx: &mut VisualTestContext, prefixes: &[&str]) -> Vec<String> {
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .filter(|s| s.role() == Some(Role::Button) && s.visible())
        .filter_map(|s| s.label().map(str::to_owned))
        .filter(|l| prefixes.iter().any(|p| l.starts_with(p)))
        .collect()
}

fn assert_unique(names: &[String]) {
    let mut seen = std::collections::BTreeSet::new();
    for n in names {
        assert!(seen.insert(n), "two buttons are named {n:?}: {names:?}");
    }
}

#[gpui::test]
fn the_drawer_and_the_tools_panel_name_their_controls_apart(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, _thread, cx) = open_thread(&f, cx);
    cx.dispatch_action(NewTerminal);
    wait_until(cx, "a terminal", |cx| ws.read_with(cx, |ws, _| ws.terminals.len() == 1));
    if !ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_dock_open(DockPlacement::Right)) {
        cx.dispatch_action(super::layout::ToggleRightPanel);
    }
    cx.run_until_parked();
    let names = buttons(cx, &["More actions", "Close terminal"]);
    assert_unique(&names);
    let menus = names.iter().filter(|n| n.starts_with("More actions: ")).count();
    assert_eq!(menus, 2, "the drawer's and the panel's menus each name their tab: {names:?}");
    assert!(
        names.iter().any(|n| n.starts_with("Close terminal pane: ")),
        "the header's close names the pane it closes: {names:?}"
    );
    assert!(
        names.iter().any(|n| n.starts_with("Close terminal: ")),
        "the tab's × still names its tab: {names:?}"
    );
}

#[gpui::test]
fn an_account_card_has_one_edit_control(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (_ws, _thread, cx) = open_thread(&f, cx);
    cx.dispatch_action(OpenSettingsSection {
        section: Section::Accounts,
    });
    cx.run_until_parked();
    let names = buttons(cx, &["Edit "]);
    assert!(!names.is_empty(), "Settings → Providers draws an Edit control");
    assert_unique(&names);
    assert!(
        names.iter().all(|n| n.starts_with("Edit account ")),
        "every account's one edit control is \"Edit account <name>\": {names:?}"
    );
}
