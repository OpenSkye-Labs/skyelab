//! Acceptance (#153): a side chat is read-only, so its turns own no file changes. The main thread edits a file while
//! a side chat's turn is open; the side chat's turn lists nothing (not even from an older build's checkpoints) and
//! takes no checkpoint, and the main thread's turn
//! still lists the file.

use super::background_keep_test::approve;
use super::changes_default_ticks_test::repo;
use super::thread::composer::Submit;
use super::thread_checkpoints::key;
use super::thread_model::Item;
use super::threads_test::resume::send_text;
use super::worktree_thread_test::{open_thread_with, wait_until};

/// The files listed under each finished turn of `view`, newest last.
fn listed(view: &gpui::Entity<super::thread::ThreadView>, cx: &mut gpui::VisualTestContext) -> Vec<Vec<String>> {
    use super::thread_items::ItemsView as _;
    view.read_with(cx, |v, _| {
        (0..v.items.len())
            .filter(|&ix| matches!(v.items[ix], Item::Done { .. }))
            .map(|ix| v.turn_files(ix).map_or(Vec::new(), |(_, f)| f.iter().map(|f| f.rel.clone()).collect()))
            .collect()
    })
}

#[gpui::test]
fn a_side_chat_turn_never_claims_the_main_threads_edit(cx: &mut gpui::TestAppContext) {
    let f = repo();
    std::fs::create_dir_all(f.project.join("src")).expect("src");
    std::fs::write(f.project.join("src/main.rs"), "fn main() {\n    println!(\"hi\");\n}\n").expect("main.rs");
    super::changes_model_test::git(&f.project, &["add", "src/main.rs"]);
    super::changes_model_test::git(&f.project, &["commit", "-q", "-m", "main"]);
    let (ws, thread, cx) = open_thread_with(&f, true, cx);
    // The fake replays a canned turn first; the edit turn after it is the one that stays open.
    send_text(&thread, "turn", cx);
    wait_until(cx, "the first turn ends", |cx| {
        thread.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running())
    });
    send_text(&thread, "permit edit", cx);
    wait_until(cx, "the main turn waits on its edit", |cx| {
        thread.read_with(cx, |t, _| {
            t.turn_running() && t.items.iter().any(|i| matches!(i, Item::Approval(a) if a.decision.is_none()))
        })
    });

    // The side chat's turn starts held, so the main thread's edit lands while it is open.
    std::fs::write(f.project.join(".fake-hold-init"), "").expect("hold");
    thread.update_in(cx, |t, window, cx| {
        t.prompt.update(cx, |p, cx| p.set_value("/side what does main print?", window, cx));
        t.submit(Submit::Send, window, cx);
    });
    wait_until(cx, "the side chat pane", |cx| ws.read_with(cx, |ws, _| ws.side_chats.len() == 1));
    let side = ws.read_with(cx, |ws, cx| ws.side_chats[0].read(cx).view.clone());
    wait_until(cx, "the side chat's turn is open", |cx| side.read_with(cx, |v, _| v.turn_running()));
    std::fs::write(
        f.project.join("src/main.rs"),
        "fn main() {\n    println!(\"hello\");\n    run();\n}\n",
    )
    .expect("the main thread's edit");
    std::fs::remove_file(f.project.join(".fake-hold-init")).expect("release");
    wait_until(cx, "the side chat's turn ends", |cx| {
        side.read_with(cx, |v, _| v.last_answer().is_some() && !v.turn_running())
    });
    // Checkpoints an older build took for this side chat, one per turn, its last one around the edit: they must not
    // show either.
    let (cwd, side_key) = side.read_with(cx, |v, _| {
        let t = v.thread.as_ref().expect("the side chat's row");
        (t.cwd.clone(), key(t))
    });
    let old = || skyelab_git::checkpoints(&cwd, &side_key).expect("list refs").len();
    let main_rs = f.project.join("src/main.rs");
    let edited = std::fs::read(&main_rs).expect("main.rs");
    let turns = listed(&side, cx).len() as u32;
    cx.run_until_parked();
    assert_eq!(old(), 0, "SIDE_CHAT_CHECKPOINTS: the side chat's turns took checkpoints");
    std::fs::write(&main_rs, "fn main() {\n    println!(\"hi\");\n}\n").expect("before");
    for n in 0..turns {
        skyelab_git::capture_checkpoint(&cwd, &side_key, n).expect("an older build's checkpoint");
    }
    std::fs::write(&main_rs, &edited).expect("after");
    skyelab_git::capture_checkpoint(&cwd, &side_key, turns).expect("an older build's checkpoint");
    side.update(cx, |v, cx| v.load_turn_files(cx));
    cx.run_until_parked();
    approve(&thread, cx);
    wait_until(cx, "the main turn ends", |cx| thread.read_with(cx, |t, _| !t.turn_running()));
    wait_until(cx, "the main turn's files load", |cx| {
        listed(&thread, cx).last().is_some_and(|l| !l.is_empty())
    });

    let side_turns = listed(&side, cx);
    assert!(!side_turns.is_empty(), "the side chat finished a turn");
    assert!(
        side_turns.iter().all(|l| l.is_empty()),
        "SIDE_CHAT_CLAIMS_EDIT: a side chat turn listed {side_turns:?}"
    );
    assert_eq!(
        listed(&thread, cx).last().cloned().unwrap_or_default(),
        vec!["src/main.rs".to_string()],
        "the main thread's turn lists its edit"
    );
}
