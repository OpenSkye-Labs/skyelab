//! Acceptance (#329): "Edit from here" on a sent message asks first, then starts a fork with the conversation up to
//! just before that message, under the same account, with the message in the fork's composer. "Revert files too" puts
//! the folder's files back as they were before it. With the account turned off for the folder, nothing is forked and
//! no file changes.

use super::changes_default_ticks_test::repo;
use super::thread::ThreadView;
use super::thread_extras::edit_from::{EditFromHere, Files, checkpoint_turn, plan};
use super::thread_items::ItemsView as _;
use super::thread_model::{Item, Record};
use super::threads_test::resume::send_text;
use super::worktree_thread_test::{Fixture, open_thread_with, wait_until};
use gpui::{Entity, VisualTestContext};

fn idle(v: &Entity<ThreadView>, cx: &mut VisualTestContext) -> bool {
    v.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running() && !t.starting)
}

/// Two turns: the first writes a.rs, the second b.rs. Returns the second message's action.
fn two_turns(f: &Fixture, a: &Entity<ThreadView>, cx: &mut VisualTestContext) -> EditFromHere {
    send_text(a, "write a.rs", cx);
    wait_until(cx, "turn 1 ends", |cx| idle(a, cx));
    send_text(a, "write b.rs", cx);
    wait_until(cx, "turn 2 ends", |cx| {
        idle(a, cx) && a.read_with(cx, |t, _| t.items.iter().any(|i| matches!(i, Item::Prompt(p) if p == "write b.rs")))
    });
    assert!(f.project.join("b.rs").exists(), "turn 2 wrote b.rs");
    a.read_with(cx, |t, _| {
        let ix = (t.items.iter())
            .position(|i| matches!(i, Item::Prompt(p) if p == "write b.rs"))
            .expect("the second prompt");
        assert!(t.edit_from(ix - 1).is_none(), "only a prompt row offers it");
        t.edit_from(ix).expect("offered")
    })
}

fn forks(f: &Fixture, src: i64) -> Vec<skyelab_store::Thread> {
    let s = f.store.lock().expect("lock");
    let project = s.thread(src).expect("read").expect("row").project_id;
    let rows = s.list_threads(project).expect("list");
    rows.into_iter().filter(|t| t.forked_from == Some(src)).collect()
}

fn click(cx: &mut VisualTestContext, id: &'static str) {
    let at = cx.debug_bounds(id).expect("drawn").center();
    cx.simulate_click(at, gpui::Modifiers::none());
}

#[gpui::test]
fn edit_from_here_forks_before_the_message_and_reverts_files(cx: &mut gpui::TestAppContext) {
    let f = repo();
    let (ws, a, cx) = open_thread_with(&f, true, cx);
    let action = two_turns(&f, &a, cx);
    let src = a.read_with(cx, |t, _| t.thread.as_ref().expect("row").id);
    // The fake replays a stored session first: two finished turns come before the message, of three.
    assert_eq!(
        (action.id, action.turns, action.turn, action.own_turns),
        (src, 2, Some(3), 3)
    );
    assert_eq!(action.text, "write b.rs");

    // Asks first: nothing forked until a choice.
    cx.dispatch_action(action.clone());
    wait_until(cx, "the confirm", |cx| cx.update(crate::ui::has_active_dialog));
    assert!(forks(&f, src).is_empty(), "FORKED_BEFORE_ASKING");
    click(cx, "edit-from-revert");
    wait_until(cx, "the fork", |_| forks(&f, src).len() == 1);
    let fork = forks(&f, src).remove(0);
    assert_eq!(fork.account_id, "acme", "same account");

    // The history up to before the message: turn 1 only.
    let prompts: Vec<String> = super::threads_test::stored_records(&f.store, fork.id)
        .into_iter()
        .filter_map(|r| match r {
            Record::Prompt(p) => Some(p),
            _ => None,
        })
        .collect();
    assert_eq!(prompts, ["write a.rs"], "HISTORY_NOT_CUT");
    // The message waits in the fork's composer.
    let view = ws.read_with(cx, |ws, cx| ws.open_view(fork.id, cx)).expect("opened");
    wait_until(cx, "the draft", |cx| {
        view.read_with(cx, |t, cx| t.prompt.read(cx).value() == "write b.rs")
    });
    // The files are as before the message: b.rs gone, a.rs kept.
    wait_until(cx, "b.rs reverted", |_| !f.project.join("b.rs").exists());
    assert!(f.project.join("a.rs").exists(), "turn 1's file kept");
    // The source keeps its whole conversation.
    assert!(a.read_with(cx, |t, _| t.items.iter().any(|i| matches!(i, Item::Prompt(p) if p == "write b.rs"))));
}

#[gpui::test]
fn edit_from_here_never_runs_under_a_turned_off_account(cx: &mut gpui::TestAppContext) {
    let f = repo();
    let (ws, a, cx) = open_thread_with(&f, true, cx);
    let action = two_turns(&f, &a, cx);
    let src = action.id;
    let row = f.store.lock().expect("lock").thread(src).expect("read").expect("row");
    let files = plan(&row.cwd, &super::thread_checkpoints::key(&row), &action, &f.store);
    let planned = match files {
        Files::Revert(plan) => plan,
        Files::No(why) => panic!("a revert plan: {why}"),
    };
    // The folder turns acme off after the confirm was shown.
    ws.update(cx, |ws, _| {
        for b in ws.config.bindings.iter_mut().filter(|b| b.path == f.project) {
            b.disabled = vec!["acme".into()];
        }
    });
    ws.update_in(cx, |ws, window, cx| ws.confirm_edit(&action, Some(planned), window, cx));
    cx.run_until_parked();
    std::thread::sleep(std::time::Duration::from_millis(200));
    cx.run_until_parked();
    assert!(forks(&f, src).is_empty(), "FORKED_UNDER_ANOTHER_ACCOUNT");
    assert!(f.project.join("b.rs").exists(), "REVERTED_UNDER_ANOTHER_ACCOUNT");
}

/// A prompt sent while an earlier one waited for its turn's end (Codex queues it: `Prompt A, Prompt B, Done A`) has
/// no point just before it, so it offers no Edit from here rather than cutting or reverting at A's start.
#[gpui::test]
fn a_queued_prompt_offers_no_edit(cx: &mut gpui::TestAppContext) {
    let f = repo();
    let (_ws, a, cx) = open_thread_with(&f, true, cx);
    send_text(&a, "write a.rs", cx);
    wait_until(cx, "turn A ends", |cx| idle(&a, cx));
    let offered = a.update(cx, |t, _| {
        let p = (t.items.iter())
            .position(|i| matches!(i, Item::Prompt(p) if p == "write a.rs"))
            .expect("prompt A");
        t.items.insert(p + 1, Item::Prompt("write b.rs".into()));
        (t.edit_from(p).is_some(), t.edit_from(p + 1).is_some())
    });
    assert_eq!(offered, (true, false), "QUEUED_PROMPT_OFFERED");
}

fn done(copied: bool) -> Item {
    Item::Done {
        is_error: false,
        duration_ms: 1,
        cost_usd: 0.0,
        total_usd: 0.0,
        usage: None,
        at_ms: None,
        error: None,
        copied,
    }
}

fn prompt(p: &str) -> Item {
    Item::Prompt(p.into())
}

/// A fork's checkpoints count only its own turns: copied ones are skipped, and a copied message offers no revert.
#[test]
fn a_forks_checkpoint_turn_counts_only_its_own_turns() {
    let items = [prompt("c"), done(true), prompt("a"), done(false), prompt("b"), done(false)];
    assert_eq!(checkpoint_turn(&items, 0), (None, 2), "COPIED_MESSAGE_REVERTS");
    assert_eq!(checkpoint_turn(&items, 2), (Some(1), 2), "FORK_TURN_MISCOUNTED");
    assert_eq!(checkpoint_turn(&items, 4), (Some(2), 2));
}

/// Review on #346: a copied divider with no checkpoint and a missing session's failed try (a checkpoint with no
/// divider) cancel out in the totals, so equal totals put A's checkpoint after A. Refused instead of guessed.
#[test]
fn a_turn_checkpointed_without_a_divider_offers_no_revert() {
    let gone = Item::Notice {
        text: super::thread_model::SESSION_GONE_NOTE.into(),
        explains_failure: false,
    };
    let items = [prompt("c"), done(true), prompt("a"), done(false), gone, prompt("b"), done(false)];
    assert_eq!(checkpoint_turn(&items, 2).0, None, "GONE_TRY_MISALIGNS");
    // A crash: a's turn checkpointed but never ended in a divider.
    let items = [prompt("x"), done(false), prompt("a"), prompt("b"), done(false), prompt("d"), done(false)];
    assert_eq!(checkpoint_turn(&items, 5).0, None, "CRASHED_TURN_MISALIGNS");
    // A message whose turn never ended.
    let items = [prompt("x"), done(false), prompt("a")];
    assert_eq!(checkpoint_turn(&items, 0).0, None, "UNENDED_TURN_MISALIGNS");
}
