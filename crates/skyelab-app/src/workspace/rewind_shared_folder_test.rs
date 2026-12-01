//! Acceptance (#160): "Rewind to before turn N" never undoes another thread's edits. Once another thread worked in
//! the same repo since turn N started (in the same folder or a sibling subfolder), or runs a turn there now, the
//! rewind is refused and nothing changes. A thread in another worktree of the repo doesn't block it.

use super::changes_default_ticks_test::repo;
use super::changes_model::Scope;
use super::concurrent_turn_files_test::changes_of;
use super::thread_checkpoints::shared_claims::{rewind_blocked, rewind_refusal};
use super::thread_checkpoints::shared_turns;
use super::threads_test::resume::send_text;
use super::worktree_thread_test::{open_thread_with, wait_until};
use skyelab_store::{NewThread, Store};
use std::path::Path;
use std::sync::{Arc, Mutex};

#[gpui::test]
fn a_rewind_over_another_threads_turn_is_refused(cx: &mut gpui::TestAppContext) {
    let f = repo();
    let (ws, a, cx) = open_thread_with(&f, true, cx);
    let idle = |v: &gpui::Entity<super::thread::ThreadView>, cx: &mut gpui::VisualTestContext| {
        v.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running() && !t.starting)
    };
    send_text(&a, "write a.rs", cx);
    wait_until(cx, "A's turn ends", |cx| idle(&a, cx));
    cx.dispatch_action(super::NewThread);
    cx.run_until_parked();
    let b = ws.read_with(cx, |ws, _| ws.open_threads.last().cloned()).expect("B");
    send_text(&b, "write b.rs", cx);
    wait_until(cx, "B's turn ends", |cx| idle(&b, cx));
    let before = |p: &str| std::fs::read_to_string(f.project.join(p)).expect("read");
    let (a_rs, b_rs) = (before("a.rs"), before("b.rs"));

    let changes = changes_of(&ws, &a, cx);
    wait_until(cx, "A's turns listed", |cx| {
        changes.read_with(cx, |c, _| c.changes.as_ref().is_some_and(|c| c.checkpoints.len() >= 2))
    });
    let turn = changes.read_with(cx, |c, _| {
        super::changes_model::turns(&c.changes.as_ref().expect("loaded").checkpoints)
    });
    let turn = *turn.last().expect("a turn");
    changes.update(cx, |c, cx| {
        c.set_scope(Scope::Turn(turn), cx);
        c.ask_rewind(turn, cx);
    });
    wait_until(cx, "the rewind answered", |cx| {
        changes.read_with(cx, |c, _| !c.busy && (c.rewind.is_some() || c.publish_error.is_some()))
    });
    let (offered, error) = changes.read_with(cx, |c, _| (c.rewind.is_some(), c.publish_error.clone()));
    assert!(!offered, "REWIND_OFFERED: a rewind that would undo B's b.rs was offered");
    assert_eq!(error.as_deref(), Some(rewind_refusal(turn).as_str()));
    assert_eq!((before("a.rs"), before("b.rs")), (a_rs, b_rs), "nothing changed");
}

fn git(dir: &Path, args: &[&str]) {
    super::changes_model_test::git(dir, args);
}

#[test]
fn rewind_is_blocked_by_the_same_repo_only() {
    let f = repo();
    let root = &f.project;
    std::fs::create_dir_all(root.join("web")).expect("web");
    std::fs::create_dir_all(root.join("api")).expect("api");
    let wt = f.project.parent().expect("parent").join("wt");
    git(root, &["worktree", "add", "-q", "-b", "side", &wt.to_string_lossy()]);
    let store = Arc::new(Mutex::new(Store::open_in_memory().expect("store")));
    let thread = |cwd: &Path| {
        let s = store.lock().expect("store");
        let p = s.create_project(&cwd.to_string_lossy(), cwd).expect("project");
        let t = s
            .create_thread(&NewThread {
                project_id: p.id,
                title: "t",
                cwd,
                account_id: "acme",
                status: "idle",
            })
            .expect("thread");
        super::thread_checkpoints::key(&t)
    };
    let (a, sibling, other_wt) = (thread(&root.join("web")), thread(&root.join("api")), thread(&wt));
    let web = root.join("web");
    skyelab_git::capture_checkpoint(&web, &a, 0).expect("A 0");
    skyelab_git::capture_checkpoint(&web, &a, 1).expect("A 1");
    assert!(!rewind_blocked(&web, &a, 1, &store), "alone: the rewind is offered");

    // A thread in another worktree checkpoints into the same refs, but its files are elsewhere.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    skyelab_git::capture_checkpoint(&wt, &other_wt, 0).expect("worktree thread");
    assert!(!rewind_blocked(&web, &a, 1, &store), "WORKTREE_BLOCKS: another worktree's thread");

    // Running now in a sibling subfolder of the same repo, no checkpoint yet newer than A's.
    shared_turns::started(&root.join("api"), &sibling);
    assert!(rewind_blocked(&web, &a, 1, &store), "RUNNING_MISSED: a turn running in the repo now");
    shared_turns::ended(&sibling);
    skyelab_git::capture_checkpoint(&root.join("api"), &sibling, 0).expect("sibling");
    assert!(rewind_blocked(&web, &a, 1, &store), "SIBLING_MISSED: a sibling subfolder's thread since then");
}

#[test]
fn an_unknown_threads_checkpoint_blocks_a_rewind() {
    let f = repo();
    let store = Arc::new(Mutex::new(Store::open_in_memory().expect("store")));
    skyelab_git::capture_checkpoint(&f.project, "a-1", 0).expect("A 0");
    std::thread::sleep(std::time::Duration::from_millis(1100));
    skyelab_git::capture_checkpoint(&f.project, "a-1", 1).expect("A 1");
    assert!(!rewind_blocked(&f.project, "a-1", 2, &store));
    // Another SkyeLab build's thread (not in this store) checkpoints in the same second as A's turn 2 start: counts.
    skyelab_git::capture_checkpoint(&f.project, "elsewhere-9", 0).expect("unknown");
    assert!(rewind_blocked(&f.project, "a-1", 2, &store), "UNKNOWN_MISSED");
    // Before turn 1 started (A's checkpoint 0), the unknown thread's checkpoint is newer too.
    assert!(rewind_blocked(&f.project, "a-1", 1, &store));
}
