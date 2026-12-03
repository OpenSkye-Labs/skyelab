//! Acceptance (#260 item 2): "Open turn N diff" always lands the Changes tab on that turn, whatever the tab showed
//! before: Working tree for another thread of the folder, or Working tree picked by hand on this thread.

use super::Page;
use super::changes::ChangesView;
use super::changes_default_ticks_test::repo;
use super::changes_model::Scope;
use super::concurrent_turn_files_test::{changes_of, overlap};
use super::thread::ThreadView;
use super::thread_items::ItemsView as _;
use super::thread_model::Item;
use super::worktree_thread_test::wait_until;
use gpui::{Entity, VisualTestContext};

/// The last turn card's turn and its first file, as its "Open turn N diff" passes them.
fn last_card(view: &Entity<ThreadView>, cx: &mut VisualTestContext) -> (u32, std::path::PathBuf) {
    view.read_with(cx, |v, _| {
        let done = (0..v.items.len())
            .rev()
            .find(|&ix| matches!(v.items[ix], Item::Done { .. }))
            .expect("a finished turn");
        let (turn, files) = v.turn_files(done).expect("the turn's files");
        (turn, files[0].path.clone())
    })
}

/// Clicks the card's "Open turn N diff" (its handler) and waits for the tab to load what it picked.
fn open_turn(
    ws: &Entity<super::Workspace>,
    view: &Entity<ThreadView>,
    cx: &mut VisualTestContext,
) -> (u32, Entity<ChangesView>) {
    let (turn, path) = last_card(view, cx);
    view.update(cx, |v, cx| v.open_turn_file(turn, &path, cx));
    cx.run_until_parked();
    let changes = changes_of(ws, view, cx);
    wait_until(cx, "the tab loaded", |cx| changes.read_with(cx, |c, _| !c.busy && c.changes.is_some()));
    (turn, changes)
}

fn scope_and_error(changes: &Entity<ChangesView>, cx: &mut VisualTestContext) -> (Scope, Option<String>) {
    changes.read_with(cx, |c, _| (c.scope, c.error.as_ref().map(|e| e.to_string())))
}

#[gpui::test]
fn open_turn_diff_lands_on_that_turn_from_another_threads_working_tree(cx: &mut gpui::TestAppContext) {
    let f = repo();
    let ((ws, a, b), cx) = overlap(&f, cx);
    // Changes open on A, Working tree.
    ws.update_in(cx, |ws, window, cx| ws.show(Page::Thread(a.downgrade()), window, cx));
    let changes = changes_of(&ws, &a, cx);
    wait_until(cx, "A's working tree", |cx| changes.read_with(cx, |c, _| c.changes.is_some() && !c.busy));
    assert_eq!(scope_and_error(&changes, cx).0, Scope::Working);

    // B shown, then its card's button.
    ws.update_in(cx, |ws, window, cx| ws.show(Page::Thread(b.downgrade()), window, cx));
    cx.run_until_parked();
    let (turn, tab) = open_turn(&ws, &b, cx);
    assert_eq!(tab, changes, "the folder's one tab");
    assert_eq!(scope_and_error(&tab, cx), (Scope::Turn(turn), None), "TURN_SCOPE after another thread");
    let follows = tab.read_with(cx, |c, _| c.thread.clone());
    assert_eq!(follows, Some(b.downgrade()), "the tab follows B");
}

#[gpui::test]
fn open_turn_diff_lands_on_that_turn_after_working_tree_was_picked(cx: &mut gpui::TestAppContext) {
    let f = repo();
    let ((ws, a, _b), cx) = overlap(&f, cx);
    ws.update_in(cx, |ws, window, cx| ws.show(Page::Thread(a.downgrade()), window, cx));
    let (turn, changes) = open_turn(&ws, &a, cx);
    assert_eq!(scope_and_error(&changes, cx).0, Scope::Turn(turn));
    changes.update(cx, |c, cx| c.set_scope(Scope::Working, cx));
    wait_until(cx, "working tree", |cx| changes.read_with(cx, |c, _| !c.busy));
    let (again, _) = open_turn(&ws, &a, cx);
    assert_eq!(scope_and_error(&changes, cx), (Scope::Turn(again), None), "TURN_SCOPE after Working tree");
}
