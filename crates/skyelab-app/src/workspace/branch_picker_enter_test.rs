//! #142: with a typed name that matches no branch, the Create row is the selected one and Enter creates the branch.

use super::git_menu_signin_test::{node, node_id};
use super::worktree_thread_test::{fixture, open_thread, wait_until};
use gpui::{Modifiers, TestAppContext};

#[gpui::test]
fn enter_creates_a_branch_that_matches_none(cx: &mut TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread(&f, cx);
    wait_until(cx, "the branch chip", |cx| {
        thread.read_with(cx, |t, _| t.composer.footer.branch.is_some())
    });
    cx.run_until_parked();
    let chip = node_id(cx, "footer-branch-pick").bounds();
    cx.simulate_click(chip.center(), Modifiers::none());
    cx.run_until_parked();
    cx.simulate_input("zz-new");
    cx.run_until_parked();
    let create = node(cx, "Create branch \"zz-new\"");
    assert_eq!(create.selected(), Some(true), "the only row is selected");
    cx.simulate_keystrokes("enter");
    let dir = f.project.clone();
    wait_until(cx, "Enter made the branch", |_| {
        skyelab_git::branches(&dir).ok().and_then(|b| b.current).as_deref() == Some("zz-new")
    });
}
