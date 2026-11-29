//! Generate never reads an untracked file that isn't ticked: with only untracked files and none ticked there is
//! nothing to describe (`picked_paths` is `None`, and Generate refuses).

use super::thread_worktree::OpenChanges;
use super::worktree_thread_test::{fixture, open_thread, wait_until};
use gpui::TestAppContext;

#[gpui::test]
fn generate_never_reads_an_unticked_untracked_file(cx: &mut TestAppContext) {
    let f = fixture();
    std::fs::write(f.project.join("secret.txt"), "SECRET_TOKEN=1\n").expect("w");
    let (ws, _thread, cx) = open_thread(&f, cx);
    cx.dispatch_action(OpenChanges);
    let changes = ws
        .read_with(cx, |ws, _| ws.changes_views.last().and_then(|c| c.upgrade()))
        .expect("changes tab");
    wait_until(cx, "listed", |cx| {
        changes.read_with(cx, |c, _| c.changes.as_ref().is_some_and(|c| !c.untracked.is_empty()))
    });
    assert!(changes.read_with(cx, |c, _| c.selected.is_empty()));
    let paths = changes.read_with(cx, |c, _| c.picked_paths());
    if let Some(paths) = paths {
        let diff = skyelab_git::commit_diff(&f.project, &paths).unwrap_or_default();
        assert!(!diff.contains("SECRET_TOKEN"), "UNTRACKED_SENT: {paths:?}");
    }
}
