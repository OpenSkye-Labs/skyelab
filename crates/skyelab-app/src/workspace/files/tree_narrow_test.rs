//! #122: at the tools panel's default width a file opened from the Files tab gets the whole tab (the tree beside it
//! left about 200 pt and every line wrapped); "Show file tree" brings the tree back, and a wide panel shows both. With
//! the tree shown, the preview's header stays inside its pane: its ✕ never runs under the divider.

use super::super::worktree_thread_test::{fixture, open_thread_with};
use super::OpenFileTree;
use super::tree_filter_test::click;
use super::tree_split_test::{open_readme, tree};
use crate::ui::dock::DockPlacement;
use crate::ui::test_support::snapshots;
use gpui::{VisualTestContext, px};

fn labels(cx: &mut VisualTestContext) -> Vec<String> {
    cx.run_until_parked();
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .filter(|s| s.visible())
        .filter_map(|s| {
            // The tree reads as "tree: Files", apart from the dock tab of the same name.
            let label = s.label()?;
            Some(match s.role() {
                Some(gpui::Role::Tree) => format!("tree: {label}"),
                _ => label.to_owned(),
            })
        })
        .collect()
}

#[gpui::test]
fn a_narrow_panel_gives_the_open_file_the_whole_tab(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, _thread, cx) = open_thread_with(&f, true, cx);
    cx.dispatch_action(OpenFileTree);
    let t = tree(&ws, cx);
    open_readme(&t, cx);
    let names = labels(cx);
    assert!(
        !names.iter().any(|n| n == "tree: Files"),
        "TREE_BESIDE at the default width: {names:?}"
    );
    let pane = cx
        .debug_bounds("file-preview-pane")
        .expect("the preview pane");
    assert!(
        pane.size.width >= px(500.),
        "PREVIEW_NARROW: {:?}",
        pane.size.width
    );

    click(cx, "Show file tree");
    let names = labels(cx);
    assert!(
        names.iter().any(|n| n == "tree: Files"),
        "SHOW_TREE: {names:?}"
    );
    assert!(
        names.iter().any(|n| n == "Hide file tree"),
        "TOGGLE_NAME: {names:?}"
    );
    click(cx, "Hide file tree");
    assert!(!labels(cx).iter().any(|n| n == "tree: Files"), "HIDE_TREE");
}

#[gpui::test]
fn a_wide_panel_shows_both_and_keeps_the_close_button_clear(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, _thread, cx) = open_thread_with(&f, true, cx);
    cx.dispatch_action(OpenFileTree);
    let t = tree(&ws, cx);
    ws.update_in(cx, |ws, window, cx| {
        ws.dock.update(cx, |d, cx| {
            d.set_dock_size(DockPlacement::Right, px(900.), window, cx)
        })
    });
    open_readme(&t, cx);
    cx.run_until_parked();
    let snaps = cx.update(|window, _| snapshots(window));
    assert!(
        snaps.iter().any(|s| s.label() == Some("Files")
            && s.role() == Some(gpui::Role::Tree)
            && s.visible()),
        "WIDE_HIDES_TREE"
    );
    let close = snaps
        .iter()
        .find(|s| s.label() == Some("Close preview"))
        .expect("the ✕");
    let divider = snaps
        .iter()
        .find(|s| s.label() == Some("Resize file explorer"))
        .expect("the divider");
    assert!(
        close.bounds().right() <= divider.bounds().left(),
        "CLOSE_UNDER_DIVIDER: ✕ {:?}, divider {:?}",
        close.bounds(),
        divider.bounds()
    );
}
