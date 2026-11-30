//! #106: the Files tree and the Changes file list read as trees: a `Tree` of `TreeItem`s with their level, folders
//! with their open state. macOS's bridge drops level and expanded state, so each row also says them in its
//! description ("folder, expanded, level 1").

use super::super::changes_names_fit_test::narrow_changes;
use super::tree_view_test::{open, paths, project};
use crate::test_wait::wait_until;
use crate::ui::test_support::{ElementSnapshot, snapshots};
use gpui::{Role, TestAppContext, VisualTestContext};

fn node(cx: &mut VisualTestContext, label: &str) -> ElementSnapshot {
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some(label))
        .unwrap_or_else(|| panic!("NO_NODE: nothing named {label:?}"))
}

#[gpui::test]
fn files_tree_rows_are_tree_items_with_level_and_state(cx: &mut TestAppContext) {
    cx.executor().allow_parking(); // git status runs as a real process
    let (_tmp, root) = project();
    let (o, cx) = open(root, cx);
    o.tree.update(cx, |t, cx| t.toggle("src", cx));
    wait_until(cx, "src listed", |cx| paths(&o, cx).len() == 7);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();

    let tree = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some("Files"))
        .expect("the tree's root");
    assert_eq!(tree.role(), Some(Role::Tree), "NOT_A_TREE");

    let src = node(cx, "src, has changes");
    assert_eq!(src.role(), Some(Role::TreeItem), "ROW_ROLE");
    assert_eq!(
        (src.level(), src.expanded()),
        (Some(1), Some(true)),
        "FOLDER_STATE"
    );
    assert_eq!(
        src.description(),
        Some("folder, expanded, level 1"),
        "SPOKEN_STATE"
    );

    let docs = node(cx, "docs");
    assert_eq!(docs.expanded(), Some(false));
    assert_eq!(docs.description(), Some("folder, collapsed, level 1"));

    let main = node(cx, "src/main.rs, modified");
    assert_eq!(main.role(), Some(Role::TreeItem));
    assert_eq!(
        (main.level(), main.expanded()),
        (Some(2), None),
        "FILE_STATE"
    );
    assert_eq!(main.description(), Some("file, level 2"));

    // #125: every row carries the id macOS's AXShowMenu needs (skyelab_ax_sys::patch_nodes), files and folders.
    for (row, path) in [(&src, "src"), (&docs, "docs"), (&main, "src/main.rs")] {
        assert_eq!(
            row.accessibility_id(),
            Some(format!("{}file-tree:{path}", crate::ui::MENU_ID_PREFIX).as_str()),
            "MENU_ID"
        );
    }
}

#[gpui::test]
fn changes_folder_rows_are_tree_items(cx: &mut TestAppContext) {
    let (_dir, _view, cx) = narrow_changes(&["scripts/build.sh"], cx);
    let folder = node(cx, "scripts");
    assert_eq!(folder.role(), Some(Role::TreeItem), "ROW_ROLE");
    assert_eq!((folder.level(), folder.expanded()), (Some(1), Some(true)));
    assert_eq!(folder.description(), Some("folder, expanded, level 1"));
    let file = node(cx, "build.sh");
    assert_eq!((file.role(), file.level()), (Some(Role::TreeItem), Some(2)));
}
