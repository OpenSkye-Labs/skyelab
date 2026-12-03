//! A follow-up is refused once its device is cut off, waits for the first project load, and calls on a stopped
//! thread's view say no agent runs there.

use super::remote_owned_test::{answer_of, closed_thread, views_of};
use super::thread_model::Item;
use super::threads_test::{fixture, setup, wait_until};
use super::*;
use gpui::TestAppContext;
use skyelab_daemon::CallGate;
use skyelab_protocol::{ErrorCode, PermissionAnswer};

#[gpui::test]
fn a_revoked_device_s_follow_up_starts_nothing(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (id, ws, cx) = closed_thread(&f, cx);

    // Revoked while the thread's row is read: no view opens. The client still waits, so only the gate stops it.
    let (gate, (reply, _waiting)) = (CallGate::default(), flume::bounded(1));
    let call = (reply, gate.clone());
    ws.update_in(cx, |ws, window, cx| ws.remote_send(id, "again", Default::default(), call, window, cx));
    gate.cancel_for_test();
    cx.run_until_parked();
    assert!(views_of(id, cx).is_empty(), "nothing opened");

    // Revoked while the thread loads (the user just opened it): the follow-up never goes in.
    let (gate, (reply, _waiting2)) = (CallGate::default(), flume::bounded(1));
    let call = (reply, gate.clone());
    ws.update_in(cx, |ws, window, cx| {
        ws.open_thread(&OpenThread { id }, window, cx);
        let view = ws.live_view(id, cx).expect("opened at once");
        assert!(view.read(cx).read_only, "still loading");
        ws.remote_send(id, "again", Default::default(), call, window, cx);
    });
    gate.cancel_for_test();
    let view = views_of(id, cx).pop().expect("the user's view");
    wait_until(cx, "the row to load", |cx| view.read_with(cx, |v, _| !v.read_only));
    cx.run_until_parked();
    view.read_with(cx, |v, _| {
        assert!(v.session.is_none(), "no agent started");
        let sent = v.items.iter().any(|i| matches!(i, Item::Prompt(p) if p == "again"));
        assert!(!sent, "the follow-up didn't go in");
    });
}

/// Whether a thread is listed is read from the store with the thread, so a follow-up before the window's first
/// project load isn't refused.
#[gpui::test]
fn a_follow_up_before_projects_load_is_taken(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (id, ws, cx) = closed_thread(&f, cx);
    let projects = ws.update(cx, |ws, _| ws.unload_projects());
    let (reply, answer) = flume::bounded(1);
    let call = (reply, CallGate::default());
    ws.update_in(cx, |ws, window, cx| ws.remote_send(id, "again", Default::default(), call, window, cx));
    assert_eq!(answer_of(&answer, cx), Ok(()), "taken while the projects load");
    ws.update(cx, |ws, _| ws.finish_load(projects));
}

#[gpui::test]
fn calls_on_a_stopped_thread_s_view_say_no_agent_runs(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (id, ws, cx) = closed_thread(&f, cx);
    ws.update_in(cx, |ws, window, cx| ws.open_thread(&OpenThread { id }, window, cx));
    let view = views_of(id, cx).pop().expect("the user's view");
    wait_until(cx, "the row to load", |cx| view.read_with(cx, |v, _| !v.read_only));
    let not_found = |r: Result<(), skyelab_protocol::RpcError>| r.map_err(|e| e.code);

    let (reply, answer) = flume::bounded(1);
    ws.update(cx, |ws, cx| ws.remote_interrupt(id, reply, cx));
    assert_eq!(not_found(answer_of(&answer, cx)), Err(ErrorCode::NotFound));
    let (reply, answer) = flume::bounded(1);
    ws.update(cx, |ws, cx| ws.remote_questions(id, "req-1", vec![], reply, cx));
    assert_eq!(not_found(answer_of(&answer, cx)), Err(ErrorCode::NotFound));
    let (reply, answer) = flume::bounded(1);
    ws.update_in(cx, |ws, window, cx| {
        ws.remote_answer(id, "req-1", PermissionAnswer::AllowOnce, reply, window, cx)
    });
    assert_eq!(not_found(answer_of(&answer, cx)), Err(ErrorCode::NotFound));
}
