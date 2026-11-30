//! Acceptance (#123): one Changes tab serves every thread in its folder, and each thread keeps its own ticks. Showing
//! another thread there (a child, a new thread) and coming back must not swap the first thread's ticks for the
//! other's defaults, nor drop a tick the user set.

use super::Page;
use super::changes_default_ticks_test::{repo, stop};
use super::changes_model_test::git;
use super::thread_worktree::OpenChanges;
use super::worktree_thread_test::{hold_turn, open_thread, wait_until};
use super::NewThread;
use gpui::TestAppContext;
use std::collections::HashSet;
use std::path::PathBuf;

fn set(names: &[&str]) -> HashSet<PathBuf> {
    names.iter().map(PathBuf::from).collect()
}

#[gpui::test]
fn ticks_survive_showing_another_thread(cx: &mut TestAppContext) {
    let f = repo();
    std::fs::write(f.project.join("src.txt"), "tracked\n").expect("w");
    git(&f.project, &["add", "src.txt"]);
    git(&f.project, &["commit", "-q", "-m", "src"]);
    std::fs::write(f.project.join("scratch.txt"), "mine\n").expect("w");
    let (ws, alpha, cx) = open_thread(&f, cx);
    hold_turn(&f, &alpha, cx);
    std::fs::write(f.project.join("made.txt"), "by the agent\n").expect("w");
    std::fs::write(f.project.join("src.txt"), "tracked, edited\n").expect("w");
    stop(&alpha, cx);

    cx.dispatch_action(OpenChanges);
    let changes = ws
        .read_with(cx, |ws, _| ws.changes_views.last().and_then(|c| c.upgrade()))
        .expect("changes tab");
    let thread_files = set(&["made.txt", "src.txt"]);
    wait_until(cx, "alpha's files ticked", |cx| {
        changes.read_with(cx, |c, _| c.selected == thread_files)
    });

    // A round trip through another thread in the same folder, with a reload while it is shown (a folder watch).
    let round_trip = |cx: &mut gpui::VisualTestContext| {
        cx.dispatch_action(NewThread);
        cx.run_until_parked();
        let beta = ws
            .read_with(cx, |ws, _| ws.open_threads.last().cloned())
            .expect("beta");
        assert_ne!(beta, alpha, "a second thread is shown");
        changes.update(cx, |c, cx| c.refresh(cx));
        cx.run_until_parked();
        ws.update_in(cx, |ws, window, cx| {
            ws.show(Page::Thread(alpha.downgrade()), window, cx)
        });
        cx.run_until_parked();
    };
    round_trip(cx);
    let ticked = changes.read_with(cx, |c, _| c.selected.clone());
    assert_eq!(ticked, thread_files, "TICKS_LOST: alpha's ticks after showing beta");
    assert_eq!(changes.read_with(cx, |c, _| c.commit_button_label()), "Commit 2 files");

    // A tick the user set stays too.
    changes.update(cx, |c, cx| c.toggle_tick(PathBuf::from("scratch.txt"), cx));
    round_trip(cx);
    let ticked = changes.read_with(cx, |c, _| c.selected.clone());
    assert_eq!(ticked, set(&["made.txt", "scratch.txt", "src.txt"]), "USER_TICK_LOST");
}
