//! Acceptance: the gaps review found around shared turns. Another thread's edits made while this thread was idle
//! belong to none of its turns; a follow-up queued behind a running turn is still tracked as running; and closing a
//! thread mid-turn stops it counting as running in its repo.

use super::changes_default_ticks_test::repo;
use super::thread::ThreadView;
use super::thread_checkpoints::shared_turns;
use super::thread_model::Item;
use super::threads_test::resume::send_text;
use super::worktree_thread_test::{open_thread_with, wait_until};
use gpui::{Entity, VisualTestContext};

fn idle(v: &Entity<ThreadView>, cx: &mut VisualTestContext) -> bool {
    v.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running() && !t.starting)
}

fn turn(v: &Entity<ThreadView>, text: &'static str, cx: &mut VisualTestContext) {
    send_text(v, text, cx);
    wait_until(cx, "the turn ends", |cx| idle(v, cx));
}

fn dones(v: &Entity<ThreadView>, cx: &mut VisualTestContext) -> usize {
    v.read_with(cx, |t, _| t.items.iter().filter(|i| matches!(i, Item::Done { .. })).count())
}

/// Every finished turn's listed files, by turn, and the last one's hidden count.
fn cards(v: &Entity<ThreadView>, cx: &mut VisualTestContext) -> (Vec<Vec<String>>, usize) {
    use super::thread_items::ItemsView as _;
    v.read_with(cx, |v, _| {
        let mut hidden = 0;
        let files = (0..v.items.len())
            .filter(|&ix| matches!(v.items[ix], Item::Done { .. }))
            .map(|d| match v.turn_files(d) {
                Some((turn, f)) => {
                    hidden = v.turn_hidden(turn);
                    f.iter().map(|f| f.rel.clone()).collect()
                }
                None => Vec::new(),
            })
            .collect();
        (files, hidden)
    })
}

fn second_thread(ws: &Entity<super::Workspace>, cx: &mut VisualTestContext) -> Entity<ThreadView> {
    cx.dispatch_action(super::NewThread);
    cx.run_until_parked();
    let b = ws.read_with(cx, |ws, _| ws.open_threads.last().cloned()).expect("B");
    turn(&b, "turn", cx);
    b
}

#[gpui::test]
fn another_threads_edits_while_this_one_was_idle_are_in_none_of_its_turns(cx: &mut gpui::TestAppContext) {
    let f = repo();
    let (ws, a, cx) = open_thread_with(&f, true, cx);
    turn(&a, "turn", cx);
    turn(&a, "write a.rs", cx);
    let b = second_thread(&ws, cx);
    turn(&b, "write b.rs", cx);
    let before = dones(&a, cx);
    turn(&a, "turn", cx);
    wait_until(cx, "A's turn files load", |cx| {
        dones(&a, cx) == before + 1 && cards(&a, cx).0.iter().flatten().any(|f| f == "a.rs")
    });
    cx.run_until_parked();
    let (files, _) = cards(&a, cx);
    assert!(
        !files.iter().flatten().any(|f| f == "b.rs"),
        "IDLE_GAP_CLAIMED: A's turns list B's b.rs: {files:?}"
    );
}

#[gpui::test]
fn a_follow_up_queued_behind_a_running_turn_is_still_shared(cx: &mut gpui::TestAppContext) {
    let f = repo();
    let (ws, a, cx) = open_thread_with(&f, true, cx);
    turn(&a, "turn", cx);
    let b = second_thread(&ws, cx);
    let flag = |n: &str| f.project.join(format!(".fake-{n}"));
    for n in ["a1", "a2"] {
        std::fs::write(flag(n), "").expect("hold");
    }
    let before = dones(&a, cx);
    send_text(&a, "write wait:a1", cx);
    wait_until(cx, "A's turn runs", |cx| a.read_with(cx, |t, _| t.turn_running()));
    // A follow-up from another device, sent mid-turn: the agent runs it as A's next turn.
    a.update_in(cx, |v, window, cx| v.submit_remote("write wait:a2 a.rs", window, cx))
        .expect("queued behind the running turn");
    std::fs::remove_file(flag("a1")).expect("release a1");
    wait_until(cx, "A's first turn ended", |cx| dones(&a, cx) == before + 1);
    cx.run_until_parked();
    turn(&b, "write b.rs", cx);
    std::fs::remove_file(flag("a2")).expect("release a2");
    wait_until(cx, "A's queued turn ends", |cx| idle(&a, cx) && dones(&a, cx) == before + 2);
    wait_until(cx, "its files load", |cx| cards(&a, cx).0.last().is_some_and(|l| !l.is_empty()));
    let (files, hidden) = cards(&a, cx);
    assert_eq!(
        (files.last().cloned().unwrap_or_default(), hidden),
        (vec!["a.rs".to_string()], 1),
        "QUEUED_TURN_CLAIMS_OTHER: A's queued turn lists B's b.rs"
    );
}

#[gpui::test]
fn closing_a_thread_mid_turn_stops_it_counting_as_running(cx: &mut gpui::TestAppContext) {
    let f = repo();
    let (ws, a, cx) = open_thread_with(&f, true, cx);
    turn(&a, "turn", cx);
    let root = shared_turns::repo_root(&f.project).expect("repo");
    std::fs::write(f.project.join(".fake-a1"), "").expect("hold");
    send_text(&a, "write wait:a1 a.rs", cx);
    wait_until(cx, "A counts as running", |_| shared_turns::running_elsewhere(&root, "nobody-0"));
    ws.update_in(cx, |ws, window, cx| ws.close_thread(&a, window, cx));
    cx.run_until_parked();
    assert!(
        !shared_turns::running_elsewhere(&root, "nobody-0"),
        "LEAKED_RUNNING_TURN: a closed thread still counts as running"
    );
    let _ = std::fs::remove_file(f.project.join(".fake-a1"));
}
