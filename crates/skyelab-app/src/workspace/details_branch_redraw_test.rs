//! The details card's branch row reads the footer's branch, so a new footer branch must change the card's
//! signature (what the card compares before it redraws).

use super::worktree_thread_test::{fixture, open_thread};
use gpui::TestAppContext;

#[gpui::test]
fn a_new_footer_branch_redraws_the_details_card(cx: &mut TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread(&f, cx);
    cx.run_until_parked();
    let before = thread.read_with(cx, |t, _| t.details_sig());
    thread.update(cx, |t, cx| {
        t.composer.footer.branch = Some("feature/elsewhere-checked-out".into());
        cx.notify();
    });
    let after = thread.read_with(cx, |t, _| t.details_sig());
    assert!(
        before != after,
        "STALE_BRANCH_ROW: the footer's branch changed but the card's sig did not"
    );
}
