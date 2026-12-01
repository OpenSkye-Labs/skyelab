//! Acceptance (#183): one Changes tab serves every thread in a folder, and it only ever shows the turns, the rewind
//! and the errors of the thread it follows. Switching thread never carries another thread's turn scope, rewind
//! refusal or pending rewind over, and a rewind loaded for one thread never changes files once the tab follows
//! another.

use super::Page;
use super::changes::ChangesView;
use super::changes_default_ticks_test::repo;
use super::changes_model::{self, Scope};
use super::concurrent_turn_files_test::{changes_of, overlap};
use super::thread::ThreadView;
use super::threads_test::resume::send_text;
use super::worktree_thread_test::{open_thread_with, wait_until};
use gpui::{Entity, VisualTestContext};

fn idle(view: &Entity<ThreadView>, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running() && !t.starting)
}

/// The turns `view`'s own checkpoints have, read from git by its key.
fn own_turns(view: &Entity<ThreadView>, cx: &mut VisualTestContext) -> Vec<u32> {
    let (dir, key) = view.read_with(cx, |v, _| {
        let key = v.thread.as_ref().map(super::thread_checkpoints::key);
        (v.cwd.clone(), key)
    });
    key.map(|k| changes_model::turns(&skyelab_git::checkpoints(&dir, &k).unwrap_or_default()))
        .unwrap_or_default()
}

/// What the tab offers: its scope, the turn chips, whether a rewind waits for a confirm, and its errors.
#[derive(Debug, PartialEq)]
struct Shown {
    scope: Scope,
    turns: Vec<u32>,
    rewind: bool,
    publish_error: Option<String>,
    error: Option<String>,
}

fn shown(changes: &Entity<ChangesView>, cx: &mut VisualTestContext) -> Shown {
    changes.read_with(cx, |c, _| Shown {
        scope: c.scope,
        turns: (c.changes.as_ref()).map_or(Vec::new(), |ch| changes_model::turns(&ch.checkpoints)),
        rewind: c.rewind.is_some() || c.rewind_wait.is_some(),
        publish_error: c.publish_error.as_ref().map(|e| e.to_string()),
        error: c.error.as_ref().map(|e| e.to_string()),
    })
}

/// Shows `view` in the center (a sidebar click) and waits for the tab to read it.
fn show(
    ws: &Entity<super::Workspace>,
    view: &Entity<ThreadView>,
    changes: &Entity<ChangesView>,
    cx: &mut VisualTestContext,
) -> Shown {
    ws.update_in(cx, |ws, window, cx| ws.show(Page::Thread(view.downgrade()), window, cx));
    let want = own_turns(view, cx);
    wait_until(cx, "the tab read the shown thread", |cx| {
        let s = shown(changes, cx);
        s.error.is_some() || (s.turns == want && changes.read_with(cx, |c, _| !c.busy))
    });
    shown(changes, cx)
}

fn clean(turns: Vec<u32>) -> Shown {
    Shown {
        scope: Scope::Working,
        turns,
        rewind: false,
        publish_error: None,
        error: None,
    }
}

#[gpui::test]
fn the_changes_tab_shows_only_the_followed_threads_turns(cx: &mut gpui::TestAppContext) {
    let f = repo();
    let ((ws, a, b), cx) = overlap(&f, cx);
    send_text(&a, "write c.rs", cx);
    wait_until(cx, "A's third turn ends", |cx| idle(&a, cx));
    let (a_turns, b_turns) = (own_turns(&a, cx), own_turns(&b, cx));
    assert!(a_turns.len() > b_turns.len(), "A has a turn B doesn't: {a_turns:?} vs {b_turns:?}");

    // A's tab: the overlapped turn's rewind is refused (#160).
    let changes = changes_of(&ws, &a, cx);
    wait_until(cx, "A's turns listed", |cx| shown(&changes, cx).turns == a_turns);
    let shared = a_turns[a_turns.len() - 2];
    changes.update(cx, |c, cx| {
        c.set_scope(Scope::Turn(shared), cx);
        c.ask_rewind(shared, cx);
    });
    wait_until(cx, "the rewind answered", |cx| shown(&changes, cx).publish_error.is_some());

    // B: its own turns only, no rewind, and not A's refusal.
    assert_eq!(show(&ws, &b, &changes, cx), clean(b_turns.clone()), "OTHER_THREAD: B after A's refusal");

    // A's last turn (one B doesn't have), then B again.
    show(&ws, &a, &changes, cx);
    let last = *a_turns.last().expect("a turn");
    changes.update(cx, |c, cx| c.set_scope(Scope::Turn(last), cx));
    wait_until(cx, "A's last turn loaded", |cx| changes.read_with(cx, |c, _| c.changes.is_some() && !c.busy));
    assert_eq!(show(&ws, &b, &changes, cx), clean(b_turns), "OTHER_THREAD: B after A's last turn");

    // A fresh thread (a child before its first turn): no turns at all.
    show(&ws, &a, &changes, cx);
    changes.update(cx, |c, cx| c.set_scope(Scope::Turn(last), cx));
    cx.dispatch_action(super::NewThread);
    cx.run_until_parked();
    let fresh = ws.read_with(cx, |ws, _| ws.open_threads.last().cloned()).expect("a new thread");
    assert_eq!(show(&ws, &fresh, &changes, cx), clean(Vec::new()), "OTHER_THREAD: a thread with no turns");

    // Back on A, a refusal belongs to the scope that raised it.
    show(&ws, &a, &changes, cx);
    changes.update(cx, |c, cx| {
        c.set_scope(Scope::Turn(shared), cx);
        c.ask_rewind(shared, cx);
    });
    wait_until(cx, "refused again", |cx| shown(&changes, cx).publish_error.is_some());
    changes.update(cx, |c, cx| c.set_scope(Scope::Turn(last), cx));
    assert_eq!(shown(&changes, cx).publish_error, None, "REFUSAL_STAYS on another scope");
}

/// Even with the switch's reset bypassed, a rewind confirmed for thread A while the tab follows B changes nothing.
#[gpui::test]
fn a_rewind_loaded_for_another_thread_changes_nothing(cx: &mut gpui::TestAppContext) {
    let f = repo();
    let (ws, a, cx) = open_thread_with(&f, true, cx);
    send_text(&a, "turn", cx);
    wait_until(cx, "A's first turn ends", |cx| idle(&a, cx));
    send_text(&a, "write a.rs", cx);
    wait_until(cx, "A's turn ends", |cx| idle(&a, cx));
    let a_rs = std::fs::read_to_string(f.project.join("a.rs")).expect("a.rs written");

    let changes = changes_of(&ws, &a, cx);
    let turn = *own_turns(&a, cx).last().expect("a turn");
    wait_until(cx, "A's turns listed", |cx| shown(&changes, cx).turns.contains(&turn));
    changes.update(cx, |c, cx| {
        c.set_scope(Scope::Turn(turn), cx);
        c.ask_rewind(turn, cx);
    });
    wait_until(cx, "the confirm shows", |cx| changes.read_with(cx, |c, _| c.rewind.is_some() && !c.busy));
    let pending = changes.update(cx, |c, _| c.rewind.take()).expect("pending");

    cx.dispatch_action(super::NewThread);
    cx.run_until_parked();
    let b = ws.read_with(cx, |ws, _| ws.open_threads.last().cloned()).expect("B");
    assert_ne!(a, b);
    send_text(&b, "turn", cx);
    wait_until(cx, "B's turn ends", |cx| idle(&b, cx));
    ws.update_in(cx, |ws, window, cx| ws.show(Page::Thread(b.downgrade()), window, cx));
    // A reset missed somewhere: A's confirm is still up while the tab follows B.
    changes.update(cx, |c, cx| {
        c.rewind = Some(pending);
        c.confirm_rewind(cx);
    });
    wait_until(cx, "the confirm answered", |cx| changes.read_with(cx, |c, _| !c.busy));
    let content = std::fs::read_to_string(f.project.join("a.rs")).ok();
    assert_eq!(content.as_deref(), Some(a_rs.as_str()), "WRONG_THREAD_REWIND: a.rs changed");
    let note = changes.read_with(cx, |c, _| c.publish_note.clone());
    assert_eq!(note, None, "WRONG_THREAD_REWIND: a rewind ran");
    assert!(shown(&changes, cx).publish_error.is_some(), "the refusal says why");
}
