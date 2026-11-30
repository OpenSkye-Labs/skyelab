//! Acceptance (#76): each sidebar row names the branch its own thread works on, not the folder's current one.
//! A new thread whose draft switched branch names the new branch from the moment its row exists (not only once its
//! first turn ends), and another thread's switch leaves the older rows alone.

use super::worktree_thread_test::{fixture, open_thread, send, wait_until};
use super::*;
use gpui::{TestAppContext, VisualTestContext};

fn row_branch(ws: &Entity<Workspace>, id: i64, cx: &mut VisualTestContext) -> Option<String> {
    let sidebar = ws.read_with(cx, |ws, _| ws.sidebar.clone());
    sidebar.read_with(cx, |s, _| {
        s.marks
            .get(&SharedString::from(format!("thread-{id}")))
            .and_then(|m| m.branch.as_ref().map(|b| b.to_string()))
    })
}

fn current(dir: &std::path::Path) -> Option<String> {
    skyelab_git::current_branch(dir).ok().flatten()
}

#[gpui::test]
fn rows_name_their_own_threads_branch(cx: &mut TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    let project = ws.read_with(cx, |ws, _| ws.projects[0].id);
    // An older thread that worked on main, and one saved before branches were recorded.
    let (old, unrecorded) = {
        let store = f.store.lock().expect("lock");
        let new = |title| skyelab_store::NewThread {
            project_id: project,
            title,
            cwd: &f.project,
            account_id: "acme",
            status: "idle",
        };
        let old = store.create_thread(&new("old")).expect("old").id;
        store.set_thread_branch(old, "main").expect("record");
        (old, store.create_thread(&new("unrecorded")).expect("unrecorded").id)
    };
    ws.update(cx, |ws, cx| ws.load_threads(cx));
    wait_until(cx, "the stored rows listed", |cx| row_branch(&ws, old, cx).is_some());

    // The draft creates feature-b before its first send (the issue's steps).
    let picker = thread.read_with(cx, |t, _| t.branch_picker.clone());
    picker.update(cx, |p, cx| {
        p.set_open(true, cx);
        p.create("feature-b".into(), cx)
    });
    let dir = f.project.clone();
    wait_until(cx, "on feature-b", |_| current(&dir).as_deref() == Some("feature-b"));
    cx.run_until_parked();
    assert_eq!(row_branch(&ws, old, cx).as_deref(), Some("main"), "FOLDER_BRANCH: the old row follows the folder");
    assert_eq!(row_branch(&ws, unrecorded, cx), None, "an unrecorded row guesses no branch");

    // The new thread's start is held, so its first turn can't have ended: its row names feature-b already.
    std::fs::write(f.project.join(".fake-hold-init"), "").expect("hold");
    send(cx);
    let id = {
        let thread = thread.clone();
        wait_until(cx, "the new thread's row", |cx| thread.read_with(cx, |t, _| t.thread.is_some()));
        thread.read_with(cx, |t, _| t.thread.as_ref().map(|t| t.id)).expect("row")
    };
    wait_until(cx, "the new row names its branch", |cx| row_branch(&ws, id, cx).is_some());
    assert_eq!(row_branch(&ws, id, cx).as_deref(), Some("feature-b"), "OLD_BRANCH_UNTIL_TURN_END");
    std::fs::remove_file(f.project.join(".fake-hold-init")).expect("release");
    wait_until(cx, "the turn ended", |cx| {
        thread.read_with(cx, |t, _| t.session.is_some() && !t.working())
    });

    // The thread's own switch relabels its row only.
    picker.update(cx, |p, cx| {
        p.set_open(true, cx);
        p.create("feature-c".into(), cx)
    });
    wait_until(cx, "the row follows its own switch", |cx| {
        row_branch(&ws, id, cx).as_deref() == Some("feature-c")
    });
    assert_eq!(row_branch(&ws, old, cx).as_deref(), Some("main"));
    let stored = f.store.lock().expect("lock").thread(id).expect("read").expect("row").branch;
    assert_eq!(stored.as_deref(), Some("feature-c"), "recorded, so a reload shows it too");

    // Switched outside SkyeLab (a terminal): the thread's next turn runs there, so its row follows.
    super::changes_model_test::git(&f.project, &["switch", "-q", "main"]);
    super::threads_test::resume::send_text(&thread, "turn", cx);
    wait_until(cx, "the next turn names the branch it ran on", |cx| {
        row_branch(&ws, id, cx).as_deref() == Some("main")
    });
}
