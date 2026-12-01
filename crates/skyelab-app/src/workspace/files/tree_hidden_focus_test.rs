//! A tree hidden beside an open file doesn't keep the keyboard focus.
use super::super::worktree_thread_test::{fixture, open_thread_with};
use super::OpenFileTree;
use super::tree_split_test::{open_readme, tree};
use gpui::Focusable as _;

#[gpui::test]
fn a_hidden_tree_does_not_keep_the_focus(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, _thread, cx) = open_thread_with(&f, true, cx);
    cx.dispatch_action(OpenFileTree);
    let t = tree(&ws, cx);
    t.update_in(cx, |t, window, cx| window.focus(&t.focus_handle(cx), cx));
    open_readme(&t, cx);
    cx.run_until_parked();
    let (shows, on_tree) = cx.update(|window, cx| {
        let t = t.read(cx);
        (t.shows_tree(), t.focus_handle(cx).is_focused(window))
    });
    assert!(
        shows || !on_tree,
        "FOCUS_ORPHANED: the tree is hidden but holds the focus"
    );
}
