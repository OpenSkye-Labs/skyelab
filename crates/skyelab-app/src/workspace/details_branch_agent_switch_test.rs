//! #172 (escaped #159's redraw test, which checked the card's sig and not its drawn label): the agent's own
//! `git switch -c` during a turn reaches the details card's branch row, the same as the footer, with no relaunch.

use super::changes_model_test::git;
use super::worktree_thread_test::{fixture, open_thread, send, wait_until};
use gpui::TestAppContext;

#[gpui::test]
fn an_agents_branch_switch_reaches_the_details_card(cx: &mut TestAppContext) {
    let f = fixture();
    // The fake agent runs `git switch -c <this>` in its folder when it starts.
    std::fs::write(f.project.join(".fake-agent-switches"), "feature/agent-switched").expect("marker");
    git(&f.project, &["add", "."]);
    git(&f.project, &["commit", "-q", "-m", "marker"]);
    let (_ws, thread, cx) = open_thread(&f, cx);
    wait_until(cx, "the footer's first branch", |cx| {
        thread.read_with(cx, |t, _| t.composer.footer.branch.is_some())
    });
    let first = thread.read_with(cx, |t, cx| t.details_branch_label(false, cx));
    assert_ne!(first, "feature/agent-switched", "precondition: the thread opened on another branch");

    send(cx);
    wait_until(cx, "the footer shows the agent's branch", |cx| {
        thread.read_with(cx, |t, _| {
            t.composer.footer.branch.as_deref() == Some("feature/agent-switched")
        })
    });
    let card = thread.read_with(cx, |t, cx| t.details_branch_label(false, cx));
    assert_eq!(
        card, "feature/agent-switched",
        "STALE_BRANCH_ROW: the footer follows the agent's switch but the card still reads {first:?}"
    );
}

/// A detached HEAD made outside the app reads as such, not as the branch the picker loaded at open.
#[gpui::test]
fn a_detached_head_reaches_the_details_card(cx: &mut TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread(&f, cx);
    wait_until(cx, "the footer's first branch", |cx| {
        thread.read_with(cx, |t, _| t.composer.footer.branch.is_some())
    });
    git(&f.project, &["switch", "-q", "--detach"]);
    thread.update(cx, |t, cx| t.refresh_footer(cx));
    wait_until(cx, "the footer reads no branch", |cx| {
        thread.read_with(cx, |t, _| t.composer.footer.branch.is_none())
    });
    let card = thread.read_with(cx, |t, cx| t.details_branch_label(false, cx));
    assert_eq!(card, "detached HEAD", "STALE_BRANCH_ROW after a detach");
}
