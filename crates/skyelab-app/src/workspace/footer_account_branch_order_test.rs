//! #69 kept under #178: in the thread page's footer the branch gives way before the account. A narrow window that
//! cuts the branch must leave the account chip whole.

use super::changes_names_fit_test::shown_fitting;
use super::shown_text;
use crate::workspace::worktree_thread_test::{fixture, open_thread, send, wait_until};
use gpui::{px, size};

const BRANCH: &str = "feature/shared-prefix/name-two";

#[gpui::test]
fn a_cut_branch_leaves_the_account_whole(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let ok = std::process::Command::new("git")
        .args(["checkout", "-q", "-b", BRANCH])
        .current_dir(&f.project)
        .env_remove("GIT_DIR")
        .status()
        .expect("git")
        .success();
    assert!(ok, "git checkout -b");
    let (_ws, thread, cx) = open_thread(&f, cx);
    cx.simulate_resize(size(px(1200.), px(800.)));
    send(cx);
    wait_until(cx, "the turn ends and the footer reads the branch", |cx| {
        thread.read_with(cx, |t, _| {
            t.thread.is_some() && !t.turn_running() && t.composer.footer.branch.is_some()
        })
    });
    let id = thread.entity_id();
    let account_sel: &'static str = Box::leak(format!("footer-account-{id}").into_boxed_str());
    shown_text::clear();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let whole = cx
        .debug_bounds(account_sel)
        .expect("the account chip at 1200 px")
        .size
        .width;

    cx.simulate_resize(size(px(900.), px(800.)));
    shown_text::clear();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let branch = shown_fitting(cx, &format!("footer-branch-{id}"));
    assert!(
        branch.starts_with('…'),
        "precondition: 900 px cuts the branch, shown {branch:?}"
    );
    let now = cx
        .debug_bounds(account_sel)
        .expect("the account chip at 900 px")
        .size
        .width;
    assert!(
        now >= whole - px(0.5),
        "ACCOUNT_BEFORE_BRANCH: the branch is cut ({branch:?}) and the account chip shrank from {whole:?} to {now:?}"
    );
}
