//! Acceptance (#49, reopened): a child that finished keeps "Done" in its parent's Lineage after a relaunch, also once
//! the child's own view opens (its link then follows the view). Quitting SkyeLab stores a finished child `stopped`
//! (its agent ended, no turn cut off), which must not read as cut short. A dropped launch (stored `stopped` before its
//! agent reported a session) and a cut-off turn keep their own words.

use super::thread::Stop;
use super::thread_details::lineage_trailing;
use super::threads_test::{
    Fixture, fixture, open_workspace, project_thread, setup, type_and_send, wait_done, wait_until,
};
use super::*;
use gpui::{TestAppContext, VisualTestContext};
use skyelab_store::{NewThread, Store};

/// What the parent's Lineage says of each child, by title.
fn words(parent: &Entity<ThreadView>, cx: &mut VisualTestContext) -> Vec<(String, String)> {
    let now = crate::ui::now_ms();
    parent.read_with(cx, |t, _| {
        t.children
            .iter()
            .map(|c| (c.title.to_string(), lineage_trailing(c, now)))
            .collect()
    })
}

fn says(said: &[(String, String)], title: &str) -> String {
    said.iter()
        .find(|(t, _)| t == title)
        .map(|(_, s)| s.clone())
        .unwrap_or_else(|| panic!("{title} listed: {said:?}"))
}

fn open(ws: &Entity<Workspace>, id: i64, cx: &mut VisualTestContext) -> Entity<ThreadView> {
    cx.dispatch_action(OpenThread { id });
    cx.run_until_parked();
    let view = ws
        .read_with(cx, |ws, cx| ws.open_view(id, cx))
        .expect("the thread opened");
    cx.run_until_parked(); // its row loads in the background, which the test executor runs to the end here
    view
}

#[gpui::test]
fn a_finished_child_reads_done_after_a_relaunch(cx: &mut TestAppContext) {
    setup(cx);
    let mut f: Fixture = fixture(true);
    let path = f._home.path().join("store.db");
    f.store = Arc::new(Mutex::new(Store::open(&path).expect("store file")));
    let (ws, vcx) = open_workspace(&f, cx);
    let parent = project_thread(&f, &ws, vcx);
    type_and_send(&parent, vcx);
    wait_done(&parent, vcx);
    parent.update_in(vcx, |t, window, cx| t.stop(&Stop, window, cx));
    wait_until(vcx, "the parent stopped", |cx| {
        parent.read_with(cx, |t, _| t.session.is_none() && t.unsaved_events == 0)
    });
    let row = parent.read_with(vcx, |t, _| t.thread.clone().expect("row"));
    // What a quit leaves: a finished child (session reported), a launch dropped before its session, a cut-off turn.
    let child = |title: &str, status: &str, session: Option<&str>| {
        let store = f.store.lock().expect("lock");
        let t = store
            .create_thread(&NewThread {
                project_id: row.project_id,
                title,
                cwd: &f.project_dir,
                account_id: "acme",
                status,
            })
            .expect("child");
        store.set_thread_parent(t.id, Some(row.id)).expect("parent");
        store.set_agent_session_id(t.id, session).expect("session");
        t.id
    };
    let done = child("Finished child", "stopped", Some("fake-sess-2"));
    let dropped = child("Dropped launch", "stopped", None);
    child("Cut-off child", "interrupted", Some("fake-sess-3"));
    let crashed = child("Crashed child", "exited", Some("fake-sess-4"));

    // The relaunch: the same file, a new workspace.
    f.store = Arc::new(Mutex::new(Store::open(&path).expect("reopen")));
    let (ws, cx) = open_workspace(&f, cx);
    let parent = open(&ws, row.id, cx);
    wait_until(cx, "the parent's links load", |cx| {
        parent.read_with(cx, |t, _| t.children.len() == 4)
    });
    let said = words(&parent, cx);
    assert_eq!(says(&said, "Finished child"), "Done", "FINISHED_CHILD_NOT_DONE: {said:?}");
    assert_eq!(says(&said, "Dropped launch"), "Stopped", "{said:?}");
    assert_eq!(says(&said, "Cut-off child"), "Interrupted", "{said:?}");
    assert_eq!(says(&said, "Crashed child"), "Stopped", "an agent that exited on its own: {said:?}");

    // Opening the children (a Lineage click, a restored tab) hands their views' state to the links.
    open(&ws, done, cx);
    open(&ws, dropped, cx);
    open(&ws, crashed, cx);
    let said = words(&parent, cx);
    assert_eq!(
        says(&said, "Finished child"),
        "Done",
        "FINISHED_CHILD_NOT_DONE once its view is open: {said:?}"
    );
    assert_eq!(says(&said, "Dropped launch"), "Stopped", "{said:?}");
    assert_eq!(says(&said, "Crashed child"), "Stopped", "{said:?}");
}
