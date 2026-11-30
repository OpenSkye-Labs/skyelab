//! Review findings on #123: a commit that ends after the tab moved to another thread resets the committing thread's
//! ticks, not the shown one's; and a ticked rename counts its old path as ticked, so every row ticked still commits
//! every change (what concludes a merge).

use super::changes_default_ticks_test::repo;
use super::changes_model_test::git;
use super::thread_worktree::OpenChanges;
use super::worktree_thread_test::{open_thread, wait_until};
use super::{NewThread, Page};
use gpui::TestAppContext;
use std::path::PathBuf;

#[gpui::test]
fn a_commit_ending_after_a_switch_keeps_the_shown_thread_s_ticks(cx: &mut TestAppContext) {
    let f = repo();
    std::fs::write(f.project.join("README.md"), "# demo\nedited\n").expect("w");
    std::fs::write(f.project.join("other.txt"), "x\n").expect("w");
    let (ws, alpha, cx) = open_thread(&f, cx);
    super::threads_test::resume::send_text(&alpha, "hi", cx);
    wait_until(cx, "turn done", |cx| alpha.read_with(cx, |t, _| t.session.is_some() && !t.working()));
    cx.dispatch_action(OpenChanges);
    let changes = ws
        .read_with(cx, |ws, _| ws.changes_views.last().and_then(|c| c.upgrade()))
        .expect("changes tab");
    let readme = PathBuf::from("README.md");
    wait_until(cx, "listed", |cx| {
        changes.read_with(cx, |c, _| c.changes.as_ref().is_some_and(|c| c.files.len() >= 2))
    });
    changes.update(cx, |c, cx| {
        c.selected.clear();
        c.toggle_tick(readme.clone(), cx)
    });
    changes.update_in(cx, |c, window, cx| {
        c.commit_message.update(cx, |m, cx| m.set_value("readme", window, cx));
        c.commit(window, cx)
    });
    // Before the commit lands: another thread is shown and the user ticks a file there.
    cx.dispatch_action(NewThread);
    cx.run_until_parked();
    let other = PathBuf::from("other.txt");
    changes.update(cx, |c, cx| {
        if !c.selected.contains(&other) {
            c.toggle_tick(other.clone(), cx)
        }
    });
    wait_until(cx, "the commit ran", |cx| {
        changes.read_with(cx, |c, _| !c.busy && (c.publish_note.is_some() || c.publish_error.is_some()))
    });
    assert_eq!(changes.read_with(cx, |c, _| c.publish_error.clone()), None);
    assert!(
        changes.read_with(cx, |c, _| c.selected.contains(&other)),
        "BETA_TICKS_CLEARED: the commit reset the shown thread's ticks"
    );
    // Back on alpha: its ticks follow its files again after its commit.
    ws.update_in(cx, |ws, window, cx| ws.show(Page::Thread(alpha.downgrade()), window, cx));
    cx.run_until_parked();
    assert!(changes.read_with(cx, |c, _| c.auto_ticks), "ALPHA_AUTO_NOT_BACK");
}

#[gpui::test]
fn every_row_ticked_with_a_rename_commits_every_change(cx: &mut TestAppContext) {
    let f = repo();
    git(&f.project, &["mv", "README.md", "DOCS.md"]);
    let (ws, _thread, cx) = open_thread(&f, cx);
    cx.dispatch_action(OpenChanges);
    let changes = ws
        .read_with(cx, |ws, _| ws.changes_views.last().and_then(|c| c.upgrade()))
        .expect("changes tab");
    wait_until(cx, "the rename listed", |cx| {
        changes.read_with(cx, |c, _| c.changes.as_ref().is_some_and(|c| !c.files.is_empty()))
    });
    changes.update(cx, |c, _| {
        c.selected = (c.changes.as_ref().expect("loaded").files.iter())
            .map(|f| f.path.clone())
            .collect()
    });
    assert_eq!(changes.read_with(cx, |c, _| c.picked_paths()), Some(Vec::new()), "RENAME_NOT_ALL");
    assert_eq!(changes.read_with(cx, |c, _| c.commit_button_label()), "Commit 1 file");
}
