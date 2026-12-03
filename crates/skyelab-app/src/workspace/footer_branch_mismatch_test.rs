//! Acceptance (#261): when the folder has another branch checked out than the one the thread ran on (its sidebar
//! row's), the footer's branch says so; when they match it reads as before. No git read: the footer's branch and the
//! thread's row are compared.

use super::worktree_thread_test::{fixture, open_thread, send, wait_until};
use crate::ui::test_support::snapshots;

fn names(cx: &mut gpui::VisualTestContext) -> Vec<String> {
    cx.run_until_parked();
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .filter_map(|s| s.label().map(str::to_owned))
        .filter(|l| l.starts_with("Branch: "))
        .collect()
}

#[gpui::test]
fn the_footer_marks_a_branch_the_thread_did_not_run_on(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread(&f, cx);
    send(cx);
    wait_until(cx, "the turn ends", |cx| {
        thread.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running())
    });
    thread.update(cx, |t, cx| {
        t.thread.as_mut().expect("row").branch = Some("feature/old".into());
        t.composer.footer.branch = Some("main".into());
        cx.notify();
    });
    assert_eq!(
        names(cx),
        ["Branch: main, thread ran on feature/old"],
        "BRANCH_MISMATCH_UNMARKED"
    );
    thread.update(cx, |t, cx| {
        t.thread.as_mut().expect("row").branch = Some("main".into());
        cx.notify();
    });
    assert_eq!(names(cx), ["Branch: main"], "a matching branch reads as before");
}
