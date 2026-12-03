//! #260 item 1: while the folder's account isn't signed in to GitHub, Pull request… is hidden (the sign-in note above
//! says why), on a tree with changes too; Commit and the note stay.

use super::changes_clean_tree_test::drawn_id;
use super::git_menu_signin_test::node;
use super::publish_test::thread_and_changes;
use super::worktree_thread_test::{fixture, wait_until};
use gpui::TestAppContext;

#[gpui::test]
fn pull_request_hides_while_signed_out(cx: &mut TestAppContext) {
    let f = fixture();
    std::fs::write(f.project.join("new.txt"), "hi\n").expect("write");
    let (_thread, changes, cx) = thread_and_changes(&f, cx);
    wait_until(cx, "the login read on a changed tree", |cx| {
        changes.read_with(cx, |c, _| {
            c.gh_out.is_some() && c.changes.as_ref().is_some_and(|ch| !ch.files.is_empty())
        })
    });
    cx.run_until_parked();
    node(cx, "Sign in to GitHub");
    assert!(drawn_id(cx, "commit").is_some(), "Commit needs no login");
    assert_eq!(drawn_id(cx, "pr-form-open"), None, "PR_SHOWN: Pull request… while signed out");
}
