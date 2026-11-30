//! A resolved merge with an untracked file in the folder: Commit with only the merge's file ticked leaves the
//! untracked file out, which can't conclude a merge, so it refuses and says what to do; the untracked file never goes
//! in.

use super::changes_model_test::git;
use super::thread_worktree::OpenChanges;
use super::worktree_thread_test::{fixture, open_thread, wait_until};
use gpui::TestAppContext;
use std::path::PathBuf;
use std::process::Command;

#[gpui::test]
fn a_resolved_merge_commits_with_an_untracked_file_present(cx: &mut TestAppContext) {
    let f = fixture();
    git(&f.project, &["checkout", "-q", "-b", "side"]);
    std::fs::write(f.project.join("README.md"), "side\n").expect("w");
    git(&f.project, &["commit", "-q", "-am", "side"]);
    git(&f.project, &["checkout", "-q", "main"]);
    std::fs::write(f.project.join("README.md"), "main\n").expect("w");
    git(&f.project, &["commit", "-q", "-am", "main"]);
    // Conflicts on purpose: its exit status is not checked.
    let _ = Command::new("git")
        .arg("-C")
        .arg(&f.project)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"])
        .args(["merge", "-q", "side"])
        .output()
        .expect("git merge");
    std::fs::write(f.project.join("README.md"), "resolved\n").expect("w");
    git(&f.project, &["add", "README.md"]);
    std::fs::write(f.project.join("scratch.txt"), "mine\n").expect("w");

    let (ws, thread, cx) = open_thread(&f, cx);
    super::threads_test::resume::send_text(&thread, "hi", cx);
    wait_until(cx, "turn done", |cx| thread.read_with(cx, |t, _| t.session.is_some() && !t.working()));
    cx.dispatch_action(OpenChanges);
    let changes = ws
        .read_with(cx, |ws, _| ws.changes_views.last().and_then(|c| c.upgrade()))
        .expect("changes tab");
    wait_until(cx, "listed", |cx| {
        changes.read_with(cx, |c, _| c.changes.as_ref().is_some_and(|c| c.files.len() >= 2))
    });
    let ticked: Vec<PathBuf> = changes.read_with(cx, |c, _| c.selected.iter().cloned().collect());
    for p in ticked {
        changes.update(cx, |c, cx| c.toggle_tick(p, cx));
    }
    changes.update(cx, |c, cx| c.toggle_tick(PathBuf::from("README.md"), cx));
    changes.update_in(cx, |c, window, cx| {
        c.commit_message.update(cx, |m, cx| m.set_value("merge side", window, cx));
        c.commit(window, cx)
    });
    wait_until(cx, "the commit ran", |cx| {
        changes.read_with(cx, |c, _| c.publish_note.is_some() || c.publish_error.is_some())
    });
    let err = changes.read_with(cx, |c, _| c.publish_error.clone()).unwrap_or_default();
    assert!(
        err.contains("merge is in progress") && err.contains("commit all files"),
        "UNCLEAR_REFUSAL: {err}"
    );
    assert!(f.project.join(".git/MERGE_HEAD").exists(), "nothing was committed");
    let status = skyelab_git::status(&f.project).expect("status");
    assert_eq!(status.untracked, [PathBuf::from("scratch.txt")], "scratch stays untracked");
}
