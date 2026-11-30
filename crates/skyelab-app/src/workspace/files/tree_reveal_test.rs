//! Acceptance (#97): a file shown in the Preview tab, however it got there, is revealed in the Files tab: its folders
//! open, its row is selected and scrolled into view. A filter that hides it is cleared; a file the tree can't list
//! is dropped at once, so a later refresh doesn't move the tree.

use super::super::Workspace;
use super::super::worktree_thread_test::{fixture, open_thread_with};
use super::OpenFileTree;
use super::tree::FileTreePanel;
use crate::test_wait::wait_until;
use crate::ui::test_support::snapshots;
use gpui::{Entity, VisualTestContext};
use std::path::{Path, PathBuf};

fn tree(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> Entity<FileTreePanel> {
    ws.read_with(cx, |ws, _| ws.files.tree.as_ref().and_then(|t| t.upgrade()))
        .expect("the Files tab")
}

fn preview(ws: &Entity<Workspace>, root: &Path, path: &str, cx: &mut VisualTestContext) {
    let (root, path) = (root.to_path_buf(), PathBuf::from(path));
    ws.update_in(cx, |ws, window, cx| {
        ws.open_preview(root, path, None, window, cx)
    });
    cx.run_until_parked();
}

/// 300 folders before `zz/deep/a.rs`, so its row starts far below the first screen.
fn deep_project(root: &Path) {
    for i in 0..300 {
        std::fs::create_dir_all(root.join(format!("d{i:03}"))).expect("mkdir");
    }
    std::fs::create_dir_all(root.join("zz/deep")).expect("mkdir");
    std::fs::write(root.join("zz/deep/a.rs"), "fn a() {}\n").expect("write");
    std::fs::write(root.join(".gitignore"), "ignored/\n").expect("write");
    std::fs::create_dir_all(root.join("ignored")).expect("mkdir");
    std::fs::write(root.join("ignored/x.txt"), "x\n").expect("write");
}

fn row_visible(cx: &mut VisualTestContext, name: &str) -> bool {
    cx.update(|window, _| snapshots(window))
        .iter()
        .any(|s| s.label().is_some_and(|l| l.starts_with(name)) && s.visible())
}

#[gpui::test]
fn a_previewed_file_is_revealed_in_the_files_tab(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    deep_project(&f.project);
    let (ws, _thread, cx) = open_thread_with(&f, false, cx);
    cx.update(|_, cx| cx.set_reduce_motion(true)); // the glide has its own test
    cx.dispatch_action(OpenFileTree);
    let t = tree(&ws, cx);
    wait_until(cx, "root listed", |cx| {
        t.read_with(cx, |t, _| !t.rows.is_empty())
    });

    // A filter that hides it is cleared.
    t.update(cx, |t, cx| t.set_filter("README", cx));
    wait_until(cx, "filtered", |cx| {
        t.read_with(cx, |t, _| t.rows.iter().any(|r| r.path == "README.md"))
    });
    preview(&ws, &f.project, "zz/deep/a.rs", cx);
    wait_until(cx, "REVEAL_SELECT: the row selected", |cx| {
        t.read_with(cx, |t, _| t.selected.as_deref() == Some("zz/deep/a.rs"))
    });
    t.read_with(cx, |t, _| {
        assert_eq!(t.filter_query(), "", "FILTER_KEPT");
        assert!(
            t.tree.open.contains("zz") && t.tree.open.contains("zz/deep"),
            "ANCESTORS_CLOSED"
        );
    });

    // The Preview tab took the dock: the scroll applies once the Files tab draws again.
    cx.dispatch_action(OpenFileTree);
    cx.run_until_parked();
    assert!(
        row_visible(cx, "zz/deep/a.rs"),
        "NOT_SCROLLED: the revealed row isn't on screen"
    );
}

#[gpui::test]
fn opening_the_files_tab_reveals_the_previewed_file(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    deep_project(&f.project);
    let (ws, _thread, cx) = open_thread_with(&f, false, cx);
    preview(&ws, &f.project, "zz/deep/a.rs", cx);
    cx.dispatch_action(OpenFileTree);
    let t = tree(&ws, cx);
    wait_until(cx, "OPEN_REVEAL: the previewed file selected", |cx| {
        t.read_with(cx, |t, _| t.selected.as_deref() == Some("zz/deep/a.rs"))
    });
}

#[gpui::test]
fn a_file_the_tree_cannot_list_is_dropped_and_refresh_moves_nothing(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    deep_project(&f.project);
    let (ws, _thread, cx) = open_thread_with(&f, false, cx);
    cx.dispatch_action(OpenFileTree);
    let t = tree(&ws, cx);
    wait_until(cx, "root listed", |cx| {
        t.read_with(cx, |t, _| !t.rows.is_empty())
    });
    cx.update(|_, cx| cx.set_reduce_motion(true)); // the reveal scroll lands at once
    t.update(cx, |t, cx| t.reveal("d150", cx));
    cx.run_until_parked();

    preview(&ws, &f.project, "ignored/x.txt", cx);
    cx.dispatch_action(OpenFileTree);
    cx.run_until_parked();
    let offset = t.read_with(cx, |t, _| t.scroll.0.borrow().base_handle.offset());
    assert_eq!(
        t.read_with(cx, |t, _| t.selected.clone()).as_deref(),
        Some("d150")
    );
    t.update(cx, |t, cx| t.refresh_now(cx));
    cx.run_until_parked();
    t.read_with(cx, |t, _| {
        assert_eq!(t.selected.as_deref(), Some("d150"), "STALE_REVEAL");
        assert_eq!(
            t.scroll.0.borrow().base_handle.offset(),
            offset,
            "STALE_SCROLL"
        );
        assert!(!t.tree.open.contains("ignored"));
    });
}
