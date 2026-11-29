//! Acceptance (#45): Create branch works while the agent sits idle between turns (a new branch from the current
//! commit keeps every file as it is); only a running turn refuses, and then the picker offers Stop in place.

use super::threads_test::resume::send_text;
use super::worktree_thread_test::{fixture, open_thread, send, wait_until};
use gpui::TestAppContext;

fn current(dir: &std::path::Path) -> Option<String> {
    skyelab_git::branches(dir).ok().and_then(|b| b.current)
}

#[gpui::test]
fn create_branch_works_while_the_agent_is_idle(cx: &mut TestAppContext) {
    let f = fixture();
    std::fs::write(f.project.join("wip.txt"), "uncommitted\n").expect("write");
    let (_ws, thread, cx) = open_thread(&f, cx);
    send(cx);
    wait_until(cx, "the turn ended, the agent idle", |cx| {
        thread.read_with(cx, |t, _| t.session.is_some() && !t.working())
    });
    let picker = thread.read_with(cx, |t, _| t.branch_picker.clone());
    picker.update(cx, |p, cx| {
        p.set_open(true, cx);
        p.create("feature/idle-agent".into(), cx)
    });
    let dir = f.project.clone();
    wait_until(cx, "the branch made or refused", |cx| {
        current(&dir).as_deref() == Some("feature/idle-agent")
            || picker.read_with(cx, |p, _| p.error.is_some())
    });
    let error = picker.read_with(cx, |p, _| p.error.clone());
    assert_eq!(error, None, "REFUSED_WHILE_IDLE");
    assert_eq!(current(&f.project).as_deref(), Some("feature/idle-agent"));
    assert_eq!(
        std::fs::read_to_string(f.project.join("wip.txt")).expect("read"),
        "uncommitted\n",
        "the changes stay"
    );
}

#[gpui::test]
fn a_running_turn_refuses_and_offers_stop(cx: &mut TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread(&f, cx);
    send_text(&thread, "hang", cx);
    wait_until(cx, "the turn running", |cx| thread.read_with(cx, |t, _| t.working()));
    let picker = thread.read_with(cx, |t, _| t.branch_picker.clone());
    picker.update(cx, |p, cx| {
        p.set_open(true, cx);
        p.create("feature/mid-turn".into(), cx)
    });
    cx.run_until_parked();
    picker.read_with(cx, |p, _| {
        assert_eq!(
            p.error.as_deref(),
            Some("Stop the turn before switching branches."),
            "the refusal names the turn"
        );
        assert!(p.offers_stop, "NO_STOP: the refusal offers no Stop");
    });
    assert_ne!(current(&f.project).as_deref(), Some("feature/mid-turn"));
    // Stop in place ends the turn, then the same Create works.
    picker.update_in(cx, |p, window, cx| p.stop_turn(window, cx));
    wait_until(cx, "the turn stopped", |cx| thread.read_with(cx, |t, _| !t.working()));
    picker.update(cx, |p, cx| p.create("feature/mid-turn".into(), cx));
    let dir = f.project.clone();
    wait_until(cx, "the branch made", |_| {
        current(&dir).as_deref() == Some("feature/mid-turn")
    });
    assert!(picker.read_with(cx, |p, _| p.error.is_none() && !p.offers_stop));
}

#[gpui::test]
fn background_work_left_by_an_idle_agent_refuses(cx: &mut TestAppContext) {
    use skyelab_agent::timeline::{Item, ToolItem};
    let f = fixture();
    let (_ws, thread, cx) = open_thread(&f, cx);
    send(cx);
    wait_until(cx, "the turn ended, the agent idle", |cx| {
        thread.read_with(cx, |t, _| t.session.is_some() && !t.working())
    });
    // The turn left a command running in the background (`npm run dev`): it would see the files change under it.
    thread.update(cx, |t, _| {
        t.items.push(Item::Tool(ToolItem {
            id: "bg".into(),
            name: "Bash".into(),
            input: String::new(),
            raw: serde_json::json!({"command": "npm run dev", "run_in_background": true}),
            result: Some("started".into()),
            is_error: false,
        }))
    });
    let picker = thread.read_with(cx, |t, _| t.branch_picker.clone());
    picker.update(cx, |p, cx| {
        p.set_open(true, cx);
        p.create("feature/under-a-job".into(), cx)
    });
    cx.run_until_parked();
    picker.read_with(cx, |p, _| {
        assert_eq!(
            p.error.as_deref(),
            Some("The agent's background work is still running. Stop the agent before switching branches."),
            "BACKGROUND_IGNORED"
        );
        assert!(p.offers_stop, "the refusal offers Stop");
    });
    assert_ne!(current(&f.project).as_deref(), Some("feature/under-a-job"));
}
