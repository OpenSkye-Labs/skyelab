//! #231: the Changes panel from the keyboard. Tab skipped the Changed files tree and every diff row's "Comment on
//! line N of <file>" button; F6 landed on a stop with no name; the scope chips and the unified/split toggles showed
//! their selected state only by colour.

use super::changes::ChangesView;
use super::changes_model::{ChangedFile, Changes, LineKind, Row, Scope};
use super::changes_model_test::git;
use super::focus_rig::{stop, stop_problem};
use super::layout::ToggleRightPanel;
use super::thread_worktree::OpenChanges;
use super::threads_test::{fixture, open_workspace, project_thread, setup};
use crate::ui::dock::DockPlacement;
use crate::ui::test_support::{focused_node, snapshots};
use gpui::{Entity, TestAppContext, VisualTestContext, px, size};
use skyelab_git::ChangeKind;
use std::path::PathBuf;

fn line(old: Option<u32>, new: Option<u32>, kind: LineKind, text: &str) -> Row {
    Row::Line {
        old,
        new,
        kind,
        text: text.into(),
    }
}

/// The issue's shape: two changed files, a few lines each.
fn diff() -> Changes {
    let file = |path: &str, first_row| ChangedFile {
        path: PathBuf::from(path),
        old_path: None,
        kind: ChangeKind::Modified,
        binary: false,
        first_row,
    };
    Changes {
        files: vec![file("src/alpha.rs", 0), file("src/beta.rs", 6)],
        rows: vec![
            Row::File(0),
            Row::Hunk("@@ -10,3 +10,3 @@".into()),
            line(Some(10), Some(10), LineKind::Context, "fn main() {"),
            line(Some(11), None, LineKind::Removed, "    old();"),
            line(None, Some(11), LineKind::Added, "    new();"),
            line(Some(12), Some(12), LineKind::Context, "}"),
            Row::File(1),
            Row::Hunk("@@ -1 +1 @@".into()),
            line(None, Some(1), LineKind::Added, "b"),
        ],
        ..Default::default()
    }
}

/// A thread's workspace at the default window with its Changes tab open inline, showing [`diff`].
pub(super) fn changes_open(cx: &mut TestAppContext) -> (Entity<ChangesView>, &mut VisualTestContext) {
    setup(cx);
    let f = fixture(true);
    git(&f.project_dir, &["init", "-q", "-b", "main"]);
    std::fs::write(f.project_dir.join("notes.md"), "one\n").expect("file");
    git(&f.project_dir, &["add", "-A"]);
    git(&f.project_dir, &["commit", "-q", "-m", "init"]);
    std::fs::write(f.project_dir.join("notes.md"), "two\n").expect("edit");
    let (ws, cx) = open_workspace(&f, cx);
    cx.update(|window, _| window.activate_window());
    let _thread = project_thread(&f, &ws, cx);
    cx.simulate_resize(size(px(1940.), px(1290.)));
    cx.dispatch_action(OpenChanges);
    cx.run_until_parked();
    if !ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_dock_open(DockPlacement::Right)) {
        cx.dispatch_action(ToggleRightPanel);
        cx.run_until_parked();
    }
    let view = ws
        .read_with(cx, |ws, _| ws.changes_views.last().and_then(|c| c.upgrade()))
        .expect("precondition: the Changes tab opened");
    view.update(cx, |v, cx| {
        v.set_loaded(diff());
        cx.notify();
    });
    cx.run_until_parked();
    std::mem::forget(f); // the fixture's folders outlive the test's windows
    (view, cx)
}

fn focused_role_name(cx: &mut VisualTestContext) -> (Option<gpui::accesskit::Role>, String) {
    cx.update(|window, _| focused_node(window)).map_or((None, String::new()), |n| {
        (n.role(), n.label().unwrap_or_default().to_owned())
    })
}

#[gpui::test]
fn tab_reaches_the_file_tree_and_the_diff_rows(cx: &mut TestAppContext) {
    let (_view, cx) = changes_open(cx);
    let mut found = Vec::new();
    // From wherever the keys are, one whole Tab cycle of the window (it passes through the panel).
    let mut names = Vec::new();
    let mut tree_stop = None;
    let mut comment_stop = None;
    for _ in 0..80 {
        cx.simulate_keystrokes("tab");
        cx.run_until_parked();
        let (role, name) = focused_role_name(cx);
        let name = if role == Some(gpui::accesskit::Role::TreeItem) {
            tree_stop.get_or_insert(names.len());
            format!("tree:{name}")
        } else {
            name
        };
        if name.starts_with("Comment on ") && comment_stop.is_none() {
            comment_stop = Some(names.len());
        }
        if names.contains(&name) && name == names[0] {
            break;
        }
        names.push(name);
    }
    if tree_stop.is_none() {
        found.push(format!("Tab never reached a Changed files row; cycle: {names:?}"));
    }
    if comment_stop.is_none() {
        found.push(format!("Tab never reached a diff row's comment button; cycle: {names:?}"));
    }
    // One stop each, not one per row: the cycle holds one tree row and one comment button.
    let tree = names.iter().filter(|n| n.starts_with("tree:")).count();
    if tree > 1 {
        found.push(format!("{tree} tree rows are Tab stops: the tree should be one roving stop"));
    }
    let rows = names.iter().filter(|n| n.starts_with("Comment on ")).count();
    if rows > 1 {
        found.push(format!("{rows} comment buttons are Tab stops: the diff should be one roving stop"));
    }
    assert!(found.is_empty(), "#231 Tab:\n{}", found.join("\n"));
}

/// Presses Tab until the focused node satisfies `want`, at most 80 times.
pub(super) fn tab_to(cx: &mut VisualTestContext, what: &str, want: impl Fn(Option<gpui::accesskit::Role>, &str) -> bool) {
    for _ in 0..80 {
        let (role, name) = focused_role_name(cx);
        if want(role, &name) {
            return;
        }
        cx.simulate_keystrokes("tab");
        cx.run_until_parked();
    }
    panic!("Tab never reached {what}");
}

#[gpui::test]
fn arrows_move_in_the_tree_and_the_diff_and_return_opens_a_comment(cx: &mut TestAppContext) {
    let (view, cx) = changes_open(cx);
    let mut found = Vec::new();

    tab_to(cx, "a file row", |role, _| role == Some(gpui::accesskit::Role::TreeItem));
    let first = focused_role_name(cx).1;
    cx.simulate_keystrokes("down");
    cx.run_until_parked();
    let (role, second) = focused_role_name(cx);
    if role != Some(gpui::accesskit::Role::TreeItem) || second == first {
        found.push(format!("Down in the tree stayed on {first:?} (now {role:?} {second:?})"));
    }
    if let Some(p) = stop_problem(cx) {
        found.push(format!("tree row: {p}"));
    }

    tab_to(cx, "a comment button", |_, name| name.starts_with("Comment on "));
    let first = focused_role_name(cx).1;
    cx.simulate_keystrokes("down");
    cx.run_until_parked();
    let next = focused_role_name(cx).1;
    if !next.starts_with("Comment on ") || next == first {
        found.push(format!("Down in the diff stayed on {first:?} (now {next:?})"));
    }
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    if view.read_with(cx, |v, _| v.draft.is_none()) {
        found.push(format!("Return on {next:?} opened no comment draft"));
    }
    assert!(found.is_empty(), "#231 arrows:\n{}", found.join("\n"));
}

#[gpui::test]
fn f6_lands_on_the_changes_panel_by_name(cx: &mut TestAppContext) {
    let (_view, cx) = changes_open(cx);
    let mut landed = Vec::new();
    for _ in 0..6 {
        cx.simulate_keystrokes("f6");
        cx.run_until_parked();
        let (role, name) = focused_role_name(cx);
        landed.push(format!("{role:?} {name:?}"));
        if name == "Changes" {
            assert!(
                matches!(role, Some(gpui::accesskit::Role::Group | gpui::accesskit::Role::Region)),
                "the Changes F6 stop is a {role:?}, not a named group"
            );
            assert!(stop(cx).is_some() || stop_problem(cx).is_none(), "the Changes stop draws no ring");
            return;
        }
    }
    panic!("F6 never landed on a stop named \"Changes\": {landed:?}");
}

#[gpui::test]
fn scope_chips_and_diff_toggles_expose_their_state(cx: &mut TestAppContext) {
    let (view, cx) = changes_open(cx);
    view.update(cx, |v, cx| v.set_scope(Scope::SinceStart, cx));
    cx.run_until_parked();
    view.update(cx, |v, cx| {
        v.set_loaded(diff());
        cx.notify();
    });
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let snaps = cx.update(|window, _| snapshots(window));
    let state = |name: &str| {
        snaps
            .iter()
            .find(|s| !s.hidden() && s.label() == Some(name))
            .map(|s| (s.checked(), s.selected()))
    };
    let mut found = Vec::new();
    // The scope is one picker naming the shown scope (#251), no longer a chip per scope.
    if !snaps.iter().any(|s| !s.hidden() && s.label() == Some("Scope: Since thread start")) {
        found.push("the scope picker doesn't name the shown scope".into());
    }
    for (name, on) in [
        ("Unified diff", true),
        ("Split diff", false),
    ] {
        match state(name) {
            None => found.push(format!("{name}: not in the tree")),
            Some((checked, selected)) if checked.or(selected) != Some(on) => found.push(format!(
                "{name}: exposes checked {checked:?} / selected {selected:?}, want {on}"
            )),
            Some(_) => {}
        }
    }
    assert!(found.is_empty(), "#231 state:\n{}", found.join("\n"));
}
