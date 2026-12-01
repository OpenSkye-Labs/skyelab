//! Accessibility-name ratchet (#106, #125, #157): `ui::test_support::name_problems` over every main surface, not
//! only Settings (PR #162). Each fix before this checked the one screen it fixed, so the next screen repeated the
//! mistake. A new surface goes in here.

use super::changes_model_test::git;
use super::files::OpenFileTree;
use super::layout::ToggleRightPanel;
use super::thread_worktree::OpenChanges;
use super::*;
use crate::ui::dock::DockPlacement;
use crate::ui::test_support::{name_problems, snapshots};

/// Problems found on a surface that wait on a filed issue: (part of the problem text, issue). Remove the entry with
/// the fix; an entry that no longer matches anything fails the test, so the list can't go stale.
const KNOWN: &[(&str, u32)] = &[];

fn check(cx: &mut VisualTestContext, surface: &str, expect: &str, found: &mut Vec<String>, used: &mut Vec<&str>) {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let snaps = cx.update(|window, _| snapshots(window));
    assert!(
        snaps.iter().any(|s| !s.hidden() && s.label() == Some(expect)),
        "precondition: {surface} shows a node named {expect:?}"
    );
    for p in name_problems(&snaps) {
        match KNOWN.iter().find(|(part, _)| p.contains(part)) {
            Some((part, _)) => used.push(part),
            None => found.push(format!("{surface}: {p}")),
        }
    }
}

#[gpui::test]
fn every_surface_names_its_controls_apart(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    git(&f.project_dir, &["init", "-q", "-b", "main"]);
    std::fs::write(f.project_dir.join("notes.md"), "one\n").expect("file");
    git(&f.project_dir, &["add", "-A"]);
    git(&f.project_dir, &["commit", "-q", "-m", "init"]);
    std::fs::write(f.project_dir.join("notes.md"), "two\n").expect("edit");
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    type_and_send(&thread, cx);
    wait_done(&thread, cx);

    let (mut found, mut used) = (Vec::new(), Vec::new());
    check(cx, "sidebar + thread + composer", "Message prompt", &mut found, &mut used);

    ws.update(cx, |ws, cx| ws.set_details_open(true, cx));
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("thread-details-card").is_some(),
        "precondition: the details card opened"
    );
    check(cx, "thread details card", "Message prompt", &mut found, &mut used);
    ws.update(cx, |ws, cx| ws.set_details_open(false, cx));

    cx.dispatch_action(OpenChanges);
    cx.run_until_parked();
    if !ws.read_with(cx, |ws, cx| {
        ws.dock.read(cx).is_dock_open(DockPlacement::Right)
    }) {
        cx.dispatch_action(ToggleRightPanel);
        cx.run_until_parked();
    }
    check(cx, "Changes panel", "Changes", &mut found, &mut used);

    cx.dispatch_action(OpenFileTree);
    cx.run_until_parked();
    check(cx, "Files panel", "Filter files", &mut found, &mut used);

    // #188: Settings' section nav names Usage and Scheduled tasks too (its rows aren't test nodes, so name_problems
    // can't see the pair): the rail's copies must be out of the tree while it shows.
    cx.dispatch_action(OpenSettings);
    check(cx, "Settings", "Search settings", &mut found, &mut used);
    let rail_copies: Vec<_> = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .filter(|s| !s.hidden() && matches!(s.label(), Some("Usage" | "Scheduled tasks")))
        .filter(|s| format!("{:?}", s.path()).contains("Name(\"rail\")"))
        .map(|s| format!("Settings: the rail's {:?} reads twice under Settings", s.label()))
        .collect();
    found.extend(rail_copies);

    ws.update_in(cx, |ws, window, cx| {
        ws.open_settings_at(crate::settings::Section::ConnectedApps, window, cx)
    });
    cx.update(super::outside_ui::open_connect);
    cx.run_until_parked();
    check(cx, "Connect dialog", "Use SkyeLab in another app", &mut found, &mut used);

    let stale: Vec<_> = KNOWN
        .iter()
        .filter(|(part, _)| !used.contains(part))
        .map(|(part, issue)| format!("{part:?} (#{issue})"))
        .collect();
    assert!(stale.is_empty(), "STALE: fixed, drop from KNOWN: {stale:?}");
    assert!(found.is_empty(), "{} name problem(s):\n{}", found.len(), found.join("\n"));
}
