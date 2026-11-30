//! Acceptance (#52): Commit starts from the files this thread changed, never from the folder's other changes
//! (an untracked scratch file or an edit made before the thread started), and the button says what it commits:
//! the ticked files, nothing else.

use super::changes_model_test::git;
use super::thread_checkpoints::key;
use super::thread_worktree::OpenChanges;
use super::worktree_thread_test::{Fixture, fixture, hold_turn, open_thread, wait_until};
use gpui::TestAppContext;
use std::collections::HashSet;
use std::path::PathBuf;

fn checkpoints(thread: &gpui::Entity<super::thread::ThreadView>, cx: &mut gpui::VisualTestContext) -> usize {
    thread
        .read_with(cx, |t, _| t.thread.clone())
        .and_then(|t| skyelab_git::checkpoints(&t.cwd, &key(&t)).ok())
        .map_or(0, |c| c.len())
}

/// The fixture's repo with its own git identity, and the fake agent's own files (its title call's log) ignored: they land whenever its title
/// call ends, and a tree that changes after the Changes tab read it makes Commit refuse.
pub(super) fn repo() -> Fixture {
    let f = fixture();
    // The repo's own identity: CI runners have no global one, and Commit runs git as the user does.
    for (k, v) in [
        ("user.name", "t"),
        ("user.email", "t@example.com"),
        ("commit.gpgsign", "false"),
    ] {
        git(&f.project, &["config", k, v]);
    }
    std::fs::write(f.project.join(".gitignore"), ".fake-*\n").expect("w");
    git(&f.project, &["add", ".gitignore"]);
    git(&f.project, &["commit", "-q", "-m", "ignore the fake's files"]);
    f
}

/// Ends the held turn with an interrupt. The default ticks read checkpoint 0 only, taken before the first turn.
pub(super) fn stop(thread: &gpui::Entity<super::thread::ThreadView>, cx: &mut gpui::VisualTestContext) {
    thread.update_in(cx, |t, window, cx| t.interrupt(&super::thread::Interrupt, window, cx));
    wait_until(cx, "the turn ended", |cx| !thread.read_with(cx, |t, _| t.working()));
    assert!(checkpoints(thread, cx) > 0, "checkpoint 0 exists");
}

/// Commits what is ticked and waits for it; a refusal fails the test with its reason.
pub(super) fn commit(changes: &gpui::Entity<super::changes::ChangesView>, message: &'static str, cx: &mut gpui::VisualTestContext) {
    changes.update_in(cx, |c, window, cx| {
        (c.publish_note, c.publish_error) = (None, None);
        c.commit_message
            .update(cx, |m, cx| m.set_value(message, window, cx));
        c.commit(window, cx)
    });
    wait_until(cx, "the commit ran", |cx| {
        changes.read_with(cx, |c, _| c.publish_note.is_some() || c.publish_error.is_some())
    });
    let error = changes.read_with(cx, |c, _| c.publish_error.clone());
    assert_eq!(error, None, "COMMIT_REFUSED");
}

#[gpui::test]
fn commit_defaults_to_the_thread_s_files(cx: &mut TestAppContext) {
    let f = repo();
    std::fs::write(f.project.join("src.txt"), "tracked\n").expect("w");
    git(&f.project, &["add", "src.txt"]);
    git(&f.project, &["commit", "-q", "-m", "src"]);
    // Before the thread: the user's untracked scratch file and an edit to a tracked file.
    std::fs::write(f.project.join("scratch.txt"), "mine\n").expect("w");
    std::fs::write(f.project.join("README.md"), "# demo\nuser edit\n").expect("w");
    let (ws, thread, cx) = open_thread(&f, cx);
    // A turn that runs until stopped: the "agent" edits while it runs.
    hold_turn(&f, &thread, cx);
    std::fs::write(f.project.join("made.txt"), "by the agent\n").expect("w");
    std::fs::write(f.project.join("src.txt"), "tracked, edited\n").expect("w");
    stop(&thread, cx);

    cx.dispatch_action(OpenChanges);
    let changes = ws
        .read_with(cx, |ws, _| ws.changes_views.last().and_then(|c| c.upgrade()))
        .expect("changes tab");
    wait_until(cx, "the working tree listed", |cx| {
        changes.read_with(cx, |c, _| {
            c.changes.as_ref().is_some_and(|c| c.files.len() >= 4)
        })
    });
    let ticked: HashSet<PathBuf> = changes.read_with(cx, |c, _| c.selected.clone());
    let want: HashSet<PathBuf> = ["made.txt", "src.txt"].map(PathBuf::from).into();
    assert_eq!(ticked, want, "DEFAULT_TICKS: only the thread's files start ticked");
    assert_eq!(
        changes.read_with(cx, |c, _| c.commit_button_label()),
        "Commit 2 files"
    );

    commit(&changes, "agent work", cx);
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(&f.project)
        .args(["show", "--name-only", "--format=", "HEAD"])
        .output()
        .expect("git show");
    let committed = String::from_utf8_lossy(&out.stdout).into_owned();
    let mut names: Vec<&str> = committed.lines().filter(|l| !l.is_empty()).collect();
    names.sort();
    assert_eq!(names, ["made.txt", "src.txt"], "the commit took the thread's files only");
    let status = skyelab_git::status(&f.project).expect("status");
    assert!(status.untracked.contains(&PathBuf::from("scratch.txt")), "scratch stays untracked");
    assert!(
        status.unstaged.iter().any(|c| c.path.as_path() == std::path::Path::new("README.md")),
        "the user's edit from before the thread stays uncommitted"
    );

    // The thread's files are in; nothing is ticked now, so Commit asks for ticks instead of sweeping in the rest.
    changes.update(cx, |c, cx| c.refresh(cx));
    wait_until(cx, "the rest listed", |cx| {
        changes.read_with(cx, |c, _| c.changes.as_ref().is_some_and(|c| c.files.len() == 2))
    });
    assert!(changes.read_with(cx, |c, _| c.selected.is_empty()));
    assert_eq!(
        changes.read_with(cx, |c, _| c.commit_button_label()),
        "Tick files to commit"
    );
    // The user's tracked edit goes in once ticked; scratch.txt, unticked, stays out.
    changes.update(cx, |c, cx| c.toggle_tick(PathBuf::from("README.md"), cx));
    commit(&changes, "user work", cx);
    let status = skyelab_git::status(&f.project).expect("status");
    assert!(status.unstaged.is_empty() && status.staged.is_empty(), "the tracked edit went in");
    assert_eq!(
        status.untracked,
        [PathBuf::from("scratch.txt")],
        "UNTRACKED_SWEPT: an unticked untracked file went in"
    );
}

#[gpui::test]
fn a_tick_the_user_changed_survives_a_reload(cx: &mut TestAppContext) {
    let f = repo();
    std::fs::write(f.project.join("scratch.txt"), "mine\n").expect("w");
    let (ws, thread, cx) = open_thread(&f, cx);
    hold_turn(&f, &thread, cx);
    std::fs::write(f.project.join("made.txt"), "by the agent\n").expect("w");
    stop(&thread, cx);
    cx.dispatch_action(OpenChanges);
    let changes = ws
        .read_with(cx, |ws, _| ws.changes_views.last().and_then(|c| c.upgrade()))
        .expect("changes tab");
    wait_until(cx, "made.txt ticked", |cx| {
        changes.read_with(cx, |c, _| c.selected.contains(&PathBuf::from("made.txt")))
    });
    // The user ticks scratch.txt too; the next read (the folder changed) keeps both.
    changes.update(cx, |c, cx| c.toggle_tick(PathBuf::from("scratch.txt"), cx));
    std::fs::write(f.project.join("made.txt"), "by the agent, again\n").expect("w");
    changes.update(cx, |c, cx| c.refresh(cx));
    cx.run_until_parked();
    let ticked = changes.read_with(cx, |c, _| c.selected.clone());
    let want: HashSet<PathBuf> = ["made.txt", "scratch.txt"].map(PathBuf::from).into();
    assert_eq!(ticked, want, "a reload overwrote the user's ticks");

    // Nothing ticked commits nothing.
    changes.update(cx, |c, cx| {
        c.toggle_tick(PathBuf::from("scratch.txt"), cx);
        c.toggle_tick(PathBuf::from("made.txt"), cx)
    });
    let label = changes.read_with(cx, |c, _| c.commit_button_label());
    assert_eq!(label, "Tick files to commit", "nothing ticked");

    // After a commit the defaults come back: the thread's next file is ticked, and only it.
    changes.update(cx, |c, cx| c.toggle_tick(PathBuf::from("made.txt"), cx));
    commit(&changes, "agent work", cx);
    hold_turn(&f, &thread, cx);
    std::fs::write(f.project.join("next.txt"), "turn 2\n").expect("w");
    stop(&thread, cx);
    changes.update(cx, |c, cx| c.refresh(cx));
    wait_until(cx, "next.txt listed", |cx| {
        changes.read_with(cx, |c, _| {
            c.changes
                .as_ref()
                .is_some_and(|c| c.files.iter().any(|f| f.path.as_path() == std::path::Path::new("next.txt")))
        })
    });
    let ticked = changes.read_with(cx, |c, _| c.selected.clone());
    let want: HashSet<PathBuf> = ["next.txt"].map(PathBuf::from).into();
    assert_eq!(ticked, want, "AUTO_NOT_BACK: defaults did not come back after the commit");
}
