//! #261 review: the footer's branch mark follows the real paths. A local thread's turn records its branch into the
//! view (so a turn on the new branch clears the mark), and a worktree thread compares with its worktree's branch, as
//! its sidebar row does.

use super::changes_model_test::git;
use super::thread_worktree::ToggleWorktree;
use super::worktree_thread_test::{fixture, open_thread, send, wait_until};
use crate::ui::test_support::snapshots;

fn branch_names(cx: &mut gpui::VisualTestContext) -> Vec<String> {
    cx.run_until_parked();
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .filter_map(|s| s.label().map(str::to_owned))
        .filter(|l| l.starts_with("Branch: "))
        .collect()
}

#[gpui::test]
fn a_turn_on_the_new_branch_clears_the_mark(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread(&f, cx);
    send(cx);
    wait_until(cx, "the first turn records its branch", |cx| {
        thread.read_with(cx, |t, _| {
            !t.turn_running() && t.thread.as_ref().and_then(|r| r.branch.clone()).is_some()
        })
    });
    let first = thread.read_with(cx, |t, _| t.thread.as_ref().and_then(|r| r.branch.clone()));
    git(&f.project, &["checkout", "-q", "-b", "feature/moved"]);
    thread.update(cx, |t, cx| t.refresh_footer(cx));
    wait_until(cx, "the footer reads the moved branch", |cx| {
        thread.read_with(cx, |t, _| t.composer.footer.branch.as_deref() == Some("feature/moved"))
    });
    let first = first.expect("recorded");
    assert_eq!(
        branch_names(cx),
        [format!("Branch: feature/moved, thread ran on {first}")]
    );
    send(cx);
    wait_until(cx, "the next turn records the new branch", |cx| {
        thread.read_with(cx, |t, _| {
            t.thread.as_ref().and_then(|r| r.branch.as_deref()) == Some("feature/moved")
        })
    });
    assert_eq!(branch_names(cx), ["Branch: feature/moved"], "MARK_NOT_CLEARED");
}

#[gpui::test]
fn a_worktree_thread_marks_a_branch_it_did_not_run_on(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread(&f, cx);
    cx.dispatch_action(ToggleWorktree);
    send(cx);
    wait_until(cx, "the worktree turn ends", |cx| {
        thread.read_with(cx, |t, _| {
            t.thread.as_ref().is_some_and(|r| r.worktree_path.is_some()) && !t.turn_running()
        })
    });
    let (wt, own) = thread.read_with(cx, |t, _| {
        let r = t.thread.as_ref().expect("row");
        (
            r.worktree_path.clone().expect("worktree"),
            r.worktree_branch.clone().expect("worktree branch"),
        )
    });
    git(std::path::Path::new(&wt), &["checkout", "-q", "-b", "feature/moved"]);
    thread.update(cx, |t, cx| t.refresh_footer(cx));
    wait_until(cx, "the footer reads the moved branch", |cx| {
        thread.read_with(cx, |t, _| t.composer.footer.branch.as_deref() == Some("feature/moved"))
    });
    assert_eq!(
        branch_names(cx),
        [format!("Branch: feature/moved, thread ran on {own}")],
        "WORKTREE_MISMATCH_UNMARKED"
    );
}
