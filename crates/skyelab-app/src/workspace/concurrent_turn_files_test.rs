//! Acceptance (#160): two threads whose turns overlap in one repo each list only the files their own edit tools
//! wrote. A file both wrote carries "also edited by another thread" instead of counts, and the rest of the turn's
//! diff (the other thread's files, files made through Bash) is only counted. A turn that ran alone still lists its
//! Bash-made files. Both turns start through the real send path, with the fake agent's `write` prompt.

use super::changes_default_ticks_test::repo;
use super::thread_checkpoints::shared_turns::ALSO_EDITED;
use super::thread::ThreadView;
use super::thread_model::Item;
use super::threads_test::resume::send_text;
use super::worktree_thread_test::{open_thread_with, wait_until};
use gpui::{Entity, VisualTestContext};

/// The last finished turn's files (with their notes) and how many it left out.
fn last_turn(view: &Entity<ThreadView>, cx: &mut VisualTestContext) -> (Vec<(String, Option<&'static str>)>, usize) {
    use super::thread_items::ItemsView as _;
    view.read_with(cx, |v, _| {
        let Some(done) = (0..v.items.len()).rev().find(|&ix| matches!(v.items[ix], Item::Done { .. })) else {
            return (Vec::new(), 0);
        };
        let Some((turn, files)) = v.turn_files(done) else {
            return (Vec::new(), 0);
        };
        (files.iter().map(|f| (f.rel.clone(), f.note)).collect(), v.turn_hidden(turn))
    })
}

/// How many `name` calls the latest prompt's turn made.
fn tools(view: &Entity<ThreadView>, name: &str, cx: &mut VisualTestContext) -> usize {
    view.read_with(cx, |v, _| {
        let from = v.items.iter().rposition(|i| matches!(i, Item::Prompt(_))).unwrap_or(0);
        v.items[from..].iter().filter(|i| matches!(i, Item::Tool(t) if t.name == name)).count()
    })
}

fn idle(view: &Entity<ThreadView>, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running() && !t.starting)
}

/// The fake replays a canned turn on its first send: get it out of the way.
fn first_turn(view: &Entity<ThreadView>, cx: &mut VisualTestContext) {
    send_text(view, "turn", cx);
    wait_until(cx, "the first turn ends", |cx| idle(view, cx));
}

#[gpui::test]
fn overlapping_threads_list_only_their_own_edits(cx: &mut gpui::TestAppContext) {
    let f = repo();
    let (ws, a, cx) = open_thread_with(&f, true, cx);
    first_turn(&a, cx);
    cx.dispatch_action(super::NewThread);
    cx.run_until_parked();
    let b = ws.read_with(cx, |ws, _| ws.open_threads.last().cloned()).expect("a second thread");
    assert_ne!(a, b, "a second thread tab");
    first_turn(&b, cx);

    let flag = |name: &str| f.project.join(format!(".fake-{name}"));
    for name in ["a1", "a2", "b1"] {
        std::fs::write(flag(name), "").expect("hold");
    }
    // A starts and holds; B writes its files while A is open; then A writes its own (and the common one) while B is
    // still open; B ends, then A.
    send_text(&a, "write wait:a1 a.rs both.rs wait:a2", cx);
    wait_until(cx, "A's turn runs", |cx| a.read_with(cx, |t, _| t.turn_running()));
    send_text(&b, "write b.rs both.rs !made.rs wait:b1", cx);
    wait_until(cx, "B made its files", |cx| tools(&b, "Bash", cx) == 1);
    std::fs::remove_file(flag("a1")).expect("release a1");
    wait_until(cx, "A wrote its files", |cx| tools(&a, "Write", cx) == 2);
    std::fs::remove_file(flag("b1")).expect("release b1");
    wait_until(cx, "B's turn ends", |cx| idle(&b, cx));
    std::fs::remove_file(flag("a2")).expect("release a2");
    wait_until(cx, "A's turn ends", |cx| idle(&a, cx));
    for (name, view) in [("A", &a), ("B", &b)] {
        wait_until(cx, &format!("{name}'s turn files load"), |cx| !last_turn(view, cx).0.is_empty());
    }

    let both = ("both.rs".to_string(), Some(ALSO_EDITED));
    assert_eq!(
        last_turn(&a, cx),
        (vec![("a.rs".to_string(), None), both.clone()], 2),
        "CLAIMS_OTHER_EDITS: A's turn lists only its own files (b.rs and made.rs are counted, not listed)"
    );
    assert_eq!(
        last_turn(&b, cx),
        (vec![("b.rs".to_string(), None), both], 2),
        "CLAIMS_OTHER_EDITS: B's turn lists only its own files (a.rs and its Bash-made made.rs are counted)"
    );
}

#[gpui::test]
fn a_turn_that_ran_alone_still_lists_its_bash_made_files(cx: &mut gpui::TestAppContext) {
    let f = repo();
    let (_ws, a, cx) = open_thread_with(&f, true, cx);
    first_turn(&a, cx);
    send_text(&a, "write solo.rs !made.rs", cx);
    wait_until(cx, "the turn ends", |cx| tools(&a, "Bash", cx) == 1 && idle(&a, cx));
    wait_until(cx, "its files load", |cx| last_turn(&a, cx).0.len() == 2);
    assert_eq!(
        last_turn(&a, cx),
        (vec![("made.rs".to_string(), None), ("solo.rs".to_string(), None)], 0),
        "a lone turn lists every file it changed"
    );
}
