//! Acceptance (#97, the dogfood note): opening a file from the Files tab keeps the tree on screen. The file shows on
//! the left of the same tab, the tree as a resizable column on the right. Unsaved edits there are never dropped
//! silently: Close preview asks, and a thread switch keeps a dirty preview open.

use super::super::Workspace;
use super::super::worktree_thread_test::{fixture, open_thread_with};
use super::OpenFileTree;
use super::tree::FileTreePanel;
use super::tree_filter_test::click;
use crate::test_wait::wait_until;
use crate::ui::dock::DockPlacement;
use crate::ui::test_support::snapshots;
use gpui::{Entity, VisualTestContext, px};

pub(super) fn tree(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> Entity<FileTreePanel> {
    ws.read_with(cx, |ws, _| ws.files.tree.as_ref().and_then(|t| t.upgrade()))
        .expect("the Files tab")
}

pub(super) fn shown_file(t: &Entity<FileTreePanel>, cx: &mut VisualTestContext) -> Option<String> {
    t.read_with(cx, |t, cx| {
        t.preview
            .as_ref()
            .map(|p| p.read(cx).path.to_string_lossy().into_owned())
    })
}

pub(super) fn open_readme(t: &Entity<FileTreePanel>, cx: &mut VisualTestContext) {
    wait_until(cx, "root listed", |cx| {
        t.read_with(cx, |t, _| t.rows.iter().any(|r| r.path == "README.md"))
    });
    t.update(cx, |t, cx| t.activate("README.md", cx));
    wait_until(cx, "README shown beside the tree", |cx| {
        shown_file(t, cx).as_deref() == Some("README.md")
    });
}

#[gpui::test]
fn a_file_opened_from_the_tree_shows_beside_it(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, _thread, cx) = open_thread_with(&f, true, cx);
    cx.dispatch_action(OpenFileTree);
    let t = tree(&ws, cx);
    open_readme(&t, cx);
    // The default panel gives the file the whole tab (tree_narrow_test); here the user shows the tree.
    t.update(cx, |t, cx| t.set_tree_shown(true, cx));
    cx.run_until_parked();

    let id = t.entity_id().into();
    assert!(
        ws.read_with(cx, |ws, cx| ws.dock_shows(DockPlacement::Right, id, cx)),
        "TAB_SWITCHED: the Files tab must stay the shown tab"
    );
    assert!(
        ws.read_with(cx, |ws, _| ws.files.preview.is_none()),
        "PREVIEW_TAB: the tree's files open in its own tab, not the Preview tab"
    );
    assert_eq!(
        t.read_with(cx, |t, _| t.explorer_w),
        px(224.),
        "DEFAULT_WIDTH"
    );
    let snaps = cx.update(|window, _| snapshots(window));
    let files = snaps
        .iter()
        .find(|s| s.label() == Some("Files") && s.role() == Some(gpui::Role::Tree))
        .expect("TREE_HIDDEN: the tree named Files is on screen");
    let divider = snaps
        .iter()
        .find(|s| s.label() == Some("Resize file explorer"))
        .expect("NO_DIVIDER");
    assert!(
        divider.bounds().right() <= files.bounds().left() + px(1.),
        "the tree is the right-hand column"
    );

    click(cx, "Resize file explorer");
    cx.simulate_keystrokes("left");
    assert_eq!(t.read_with(cx, |t, _| t.explorer_w), px(240.), "KEY_LEFT");
    cx.simulate_keystrokes("home");
    assert_eq!(t.read_with(cx, |t, _| t.explorer_w), px(160.), "KEY_HOME");
    cx.simulate_keystrokes("end");
    assert_eq!(t.read_with(cx, |t, _| t.explorer_w), px(560.), "KEY_END");
    cx.simulate_keystrokes("end left left");
    assert_eq!(t.read_with(cx, |t, _| t.explorer_w), px(560.), "CLAMP");

    click(cx, "Close preview");
    assert_eq!(shown_file(&t, cx), None, "CLOSE_PREVIEW");
}

#[gpui::test]
fn unsaved_edits_beside_the_tree_are_never_dropped(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, _thread, cx) = open_thread_with(&f, true, cx);
    cx.dispatch_action(OpenFileTree);
    let t = tree(&ws, cx);
    open_readme(&t, cx);
    let p = t
        .read_with(cx, |t, _| t.preview.clone())
        .expect("the preview");
    p.update_in(cx, |p, window, cx| p.toggle_edit(window, cx));
    cx.run_until_parked();
    cx.simulate_input("edit ");
    cx.run_until_parked();
    let text =
        |cx: &mut VisualTestContext| p.read_with(cx, |p, cx| p.editor.read(cx).value().to_string());
    assert!(text(cx).contains("edit "), "typed into the preview");

    click(cx, "Back to files"); // the default width gives the preview the whole tab (#290)
    assert!(
        cx.update(crate::ui::has_active_dialog),
        "CLOSE_SILENT: Close preview must ask Save / Discard / Cancel"
    );
    click(cx, "Cancel");
    assert_eq!(
        shown_file(&t, cx).as_deref(),
        Some("README.md"),
        "CANCEL_CLOSED"
    );
    assert!(text(cx).contains("edit "), "CANCEL_LOST_EDITS");

    // The tree follows another folder: a dirty preview stays on its own file.
    let other = f.project.join("other");
    std::fs::create_dir_all(&other).expect("mkdir");
    t.update(cx, |t, cx| t.set_root(other.clone(), cx));
    cx.run_until_parked();
    assert_eq!(
        shown_file(&t, cx).as_deref(),
        Some("README.md"),
        "ROOT_CHANGE_DROPPED_EDITS"
    );
    assert!(text(cx).contains("edit "));
}

#[gpui::test]
fn a_clean_preview_closes_when_the_tree_follows_another_folder(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, _thread, cx) = open_thread_with(&f, true, cx);
    cx.dispatch_action(OpenFileTree);
    let t = tree(&ws, cx);
    open_readme(&t, cx);
    let other = f.project.join("other");
    std::fs::create_dir_all(&other).expect("mkdir");
    t.update(cx, |t, cx| t.set_root(other, cx));
    cx.run_until_parked();
    assert_eq!(shown_file(&t, cx), None, "STALE_PREVIEW");
}

fn pane_widths(cx: &mut VisualTestContext) -> (gpui::Pixels, gpui::Pixels) {
    let preview = cx
        .debug_bounds("file-preview-pane")
        .expect("the preview pane");
    let tree = cx
        .debug_bounds("file-tree-column")
        .expect("the tree column");
    (preview.size.width, tree.size.width)
}

/// #122 (T3's Files split): with the tree shown, the preview is the wider pane at the default panel width, and on a
/// narrower panel the tree gives way to its 160 px floor before the preview drops under 256 px.
#[gpui::test]
fn the_preview_keeps_a_readable_width_beside_the_tree(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, _thread, cx) = open_thread_with(&f, true, cx);
    cx.dispatch_action(OpenFileTree);
    let t = tree(&ws, cx);
    open_readme(&t, cx);
    t.update(cx, |t, cx| t.set_tree_shown(true, cx)); // shown by the user, whatever the width
    let dock = |w: f32, cx: &mut VisualTestContext| {
        ws.update_in(cx, |ws, window, cx| {
            ws.dock.update(cx, |d, cx| {
                d.set_dock_size(DockPlacement::Right, px(w), window, cx)
            })
        });
        cx.run_until_parked();
    };

    dock(560., cx);
    let (preview, tree_w) = pane_widths(cx);
    assert!(
        preview > tree_w,
        "TREE_WIDER: preview {preview:?}, tree {tree_w:?}"
    );
    assert!(preview >= px(300.), "PREVIEW_NARROW at 560: {preview:?}");

    dock(440., cx);
    let (preview, tree_w) = pane_widths(cx);
    assert!(
        preview >= px(255.5),
        "PREVIEW_STARVED at 440: {preview:?} (tree {tree_w:?})"
    );

    dock(340., cx);
    let (preview, tree_w) = pane_widths(cx);
    assert!(
        (tree_w - px(160.)).abs() < px(1.),
        "TREE_NOT_AT_FLOOR at 340: {tree_w:?}"
    );
    assert!(preview >= px(160.), "PREVIEW_STARVED at 340: {preview:?}");
}
