//! Acceptance (#159): a worktree thread's branch row says "(not checked out)" when its recorded branch differs from
//! the branch the composer footer shows; when they match, or the footer has none, the row is just the branch.

use super::thread_details::worktree_branch_label;

#[test]
fn a_branch_not_checked_out_says_so() {
    assert_eq!(
        worktree_branch_label("feature/old-work".into(), Some("main")),
        "feature/old-work (not checked out)"
    );
    assert_eq!(
        worktree_branch_label("feature/old-work".into(), Some("feature/old-work")),
        "feature/old-work"
    );
    assert_eq!(worktree_branch_label("feature/old-work".into(), None), "feature/old-work");
}
