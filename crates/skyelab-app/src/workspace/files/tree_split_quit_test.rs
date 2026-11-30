//! Review proof (skeptic, #97): a dirty preview beside the tree is an unsaved file to the quit guard, as the Preview
//! tab's is.

use super::super::worktree_thread_test::{fixture, open_thread_with};
use super::OpenFileTree;
use crate::test_wait::wait_until;
use crate::workspace::quit_guard::{Blocker, blockers};

#[gpui::test]
fn quit_lists_unsaved_edits_beside_the_tree(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, _thread, cx) = open_thread_with(&f, true, cx);
    cx.dispatch_action(OpenFileTree);
    let t = ws
        .read_with(cx, |ws, _| ws.files.tree.as_ref().and_then(|t| t.upgrade()))
        .expect("the Files tab");
    wait_until(cx, "root listed", |cx| {
        t.read_with(cx, |t, _| t.rows.iter().any(|r| r.path == "README.md"))
    });
    t.update(cx, |t, cx| t.activate("README.md", cx));
    wait_until(cx, "README shown beside the tree", |cx| {
        t.read_with(cx, |t, _| t.preview.is_some())
    });
    let p = t
        .read_with(cx, |t, _| t.preview.clone())
        .expect("the preview");
    p.update_in(cx, |p, window, cx| p.toggle_edit(window, cx));
    cx.run_until_parked();
    cx.simulate_input("edit ");
    cx.run_until_parked();
    assert!(
        p.read_with(cx, |p, _| p.unsaved()),
        "typed into the preview"
    );

    let items = cx.update(|_, cx| blockers(cx));
    assert!(
        items.iter().any(|(_, b)| *b == Blocker::Unsaved),
        "QUIT_DROPS_EDITS: the quit guard misses the Files tab's dirty preview: {items:?}"
    );
}
