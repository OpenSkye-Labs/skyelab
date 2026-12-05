//! #290 item 5: a file opened in a narrow Files tab takes the whole tab; its header leads with a Back to files button
//! (not a lone ✕) that brings the tree back. Beside a shown tree it stays Close preview.

use super::super::worktree_thread_test::{fixture, open_thread_with};
use super::OpenFileTree;
use super::tree_filter_test::click;
use super::tree_split_test::{open_readme, shown_file, tree};
use crate::ui::test_support::snapshots;
use gpui::VisualTestContext;

fn has(cx: &mut VisualTestContext, label: &str) -> bool {
    cx.run_until_parked();
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .any(|s| s.visible() && s.label() == Some(label))
}

#[gpui::test]
fn a_whole_tab_preview_goes_back_to_the_files(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, _thread, cx) = open_thread_with(&f, true, cx);
    cx.dispatch_action(OpenFileTree);
    let t = tree(&ws, cx);
    open_readme(&t, cx);
    assert!(
        has(cx, "Back to files"),
        "NO_BACK: the whole-tab preview has no way back named as one"
    );
    assert!(!has(cx, "Close preview"), "a lone ✕ beside Back");
    let back = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some("Back to files"))
        .expect("the back button")
        .bounds();
    let title = cx.debug_bounds("file-preview-pane").expect("the pane");
    assert!(
        back.left() - title.left() < gpui::px(40.),
        "BACK_NOT_LEADING: {back:?} in {title:?}"
    );
    click(cx, "Back to files");
    assert_eq!(shown_file(&t, cx), None, "Back closes the preview");

    open_readme(&t, cx);
    click(cx, "Show file tree");
    assert!(has(cx, "Close preview"), "beside the tree it closes");
    assert!(!has(cx, "Back to files"));
}
