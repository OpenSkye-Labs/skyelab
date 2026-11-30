//! Acceptance (#123): the checkboxes are the commit. With nothing ticked the button says so and Commit commits
//! nothing; it never falls back to "every tracked change" behind empty checkboxes.

use super::changes_default_ticks_test::repo;
use super::thread_worktree::OpenChanges;
use super::worktree_thread_test::{open_thread, wait_until};
use gpui::TestAppContext;
use std::path::PathBuf;

fn head(dir: &std::path::Path) -> String {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["rev-parse", "HEAD"])
        .output()
        .expect("git rev-parse");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

#[gpui::test]
fn nothing_ticked_commits_nothing(cx: &mut TestAppContext) {
    let f = repo();
    std::fs::write(f.project.join("README.md"), "# demo\nedited\n").expect("w");
    let (ws, _thread, cx) = open_thread(&f, cx);
    cx.dispatch_action(OpenChanges);
    let changes = ws
        .read_with(cx, |ws, _| ws.changes_views.last().and_then(|c| c.upgrade()))
        .expect("changes tab");
    let readme = PathBuf::from("README.md");
    wait_until(cx, "README.md ticked", |cx| {
        changes.read_with(cx, |c, _| c.selected.contains(&readme))
    });
    assert_eq!(changes.read_with(cx, |c, _| c.commit_button_label()), "Commit 1 file");

    changes.update(cx, |c, cx| c.toggle_tick(readme.clone(), cx));
    assert_eq!(
        changes.read_with(cx, |c, _| c.commit_button_label()),
        "Tick files to commit",
        "EMPTY_TICKS_COMMIT: the button promises files no checkbox shows"
    );
    assert_eq!(changes.read_with(cx, |c, _| c.picked_paths()), None, "nothing to commit or describe");

    let before = head(&f.project);
    changes.update_in(cx, |c, window, cx| {
        c.commit_message.update(cx, |m, cx| m.set_value("nope", window, cx));
        c.commit(window, cx)
    });
    wait_until(cx, "the commit was refused", |cx| {
        changes.read_with(cx, |c, _| c.publish_error.is_some() || c.publish_note.is_some())
    });
    assert!(changes.read_with(cx, |c, _| c.publish_error.is_some()), "Commit refused");
    assert_eq!(head(&f.project), before, "nothing was committed");
}
