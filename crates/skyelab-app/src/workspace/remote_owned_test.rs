//! This machine owns its threads: a client's follow-up resumes a thread whose tab was closed in one background view
//! (never a second agent), and interrupts and approvals then reach it there.

use super::thread::ThreadView;
use super::thread_model::Item;
use super::threads_test::resume::stopped_thread;
use super::threads_test::{fixture, setup, wait_until};
use super::*;
use gpui::{TestAppContext, VisualTestContext};
use skyelab_protocol::{ErrorCode, PermissionAnswer, RpcError};

pub(super) type Answer = flume::Receiver<Result<(), RpcError>>;

pub(super) fn answer_of(answer: &Answer, cx: &mut VisualTestContext) -> Result<(), RpcError> {
    wait_until(cx, "the remote call's answer", |_| !answer.is_empty());
    answer.try_recv().expect("answered")
}

/// Views of thread `id` app-wide.
pub(super) fn views_of(id: i64, cx: &mut VisualTestContext) -> Vec<Entity<ThreadView>> {
    cx.update(|_, cx| {
        let all = cx.try_global::<windows::Windows>().map(|w| w.threads.clone());
        all.unwrap_or_default()
            .into_iter()
            .filter(|v| v.read(cx).thread.as_ref().map(|t| t.id) == Some(id))
            .collect()
    })
}

/// A stopped thread whose tab was then closed: no view of it is left anywhere.
pub(super) fn closed_thread<'a>(
    f: &threads_test::Fixture,
    cx: &'a mut TestAppContext,
) -> (i64, Entity<Workspace>, &'a mut VisualTestContext) {
    let (row, ws, cx) = stopped_thread(f, cx);
    let view = ws.read_with(cx, |ws, cx| ws.open_view(row.id, cx)).expect("its tab");
    ws.update_in(cx, |ws, window, cx| ws.close_thread(&view, window, cx));
    cx.run_until_parked();
    assert!(views_of(row.id, cx).is_empty(), "the tab is closed");
    (row.id, ws, cx)
}

pub(super) fn send(ws: &Entity<Workspace>, id: i64, text: &str, cx: &mut VisualTestContext) -> Answer {
    let (reply, answer) = flume::bounded(1);
    let call = (reply, Default::default());
    ws.update_in(cx, |ws, window, cx| ws.remote_send(id, text, Default::default(), call, window, cx));
    answer
}

#[gpui::test]
fn a_follow_up_to_a_closed_thread_resumes_it_and_reuses_that_view(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (id, ws, cx) = closed_thread(&f, cx);

    let answer = send(&ws, id, "again", cx);
    assert_eq!(answer_of(&answer, cx), Ok(()), "the client hears it was taken");
    let views = views_of(id, cx);
    assert_eq!(views.len(), 1, "one background view");
    let view = views[0].clone();
    wait_until(cx, "the resumed turn's prompt", |cx| {
        view.read_with(cx, |v, _| {
            v.items.iter().any(|i| matches!(i, Item::Prompt(p) if p == "again"))
        })
    });
    view.read_with(cx, |v, _| {
        assert!(v.session.is_some(), "its agent runs");
        assert!(v.background, "opened without taking the user's page");
    });

    // A second follow-up and an interrupt reach the same view: no second agent for one thread.
    let answer = send(&ws, id, "and again", cx);
    assert_eq!(answer_of(&answer, cx), Ok(()));
    let (reply, answer) = flume::bounded(1);
    ws.update(cx, |ws, cx| ws.remote_interrupt(id, reply, cx));
    assert_eq!(answer_of(&answer, cx), Ok(()), "the interrupt reached the agent");
    assert_eq!(views_of(id, cx), vec![view.clone()], "still the one view");

    // The user opening it later sees that same live view.
    ws.update_in(cx, |ws, window, cx| ws.open_thread(&OpenThread { id }, window, cx));
    cx.run_until_parked();
    let shown = ws.read_with(cx, |ws, cx| ws.current_thread().filter(|_| ws.open_view(id, cx).is_some()));
    assert_eq!(shown, Some(view));
}

#[gpui::test]
fn an_approval_from_the_client_reaches_a_thread_resumed_in_the_background(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (id, ws, cx) = closed_thread(&f, cx);
    // Ask mode, so `permit` waits on an answer rather than running.
    let store = f.store.lock().expect("lock");
    store.set_thread_permission_mode(id, "default").expect("mode");
    drop(store);

    let answer = send(&ws, id, "permit", cx);
    assert_eq!(answer_of(&answer, cx), Ok(()));
    let view = views_of(id, cx).pop().expect("the background view");
    let pending = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            v.items.iter().find_map(|i| match i {
                Item::Approval(a) if a.decision.is_none() => Some(a.id.clone()),
                _ => None,
            })
        })
    };
    wait_until(cx, "the agent to ask", |cx| pending(cx).is_some());
    let request = pending(cx).expect("a request waiting");
    let (reply, answer) = flume::bounded(1);
    ws.update_in(cx, |ws, window, cx| {
        ws.remote_answer(id, &request, PermissionAnswer::AllowOnce, reply, window, cx)
    });
    assert_eq!(answer_of(&answer, cx), Ok(()), "the agent took the answer");
    assert!(pending(cx).is_none(), "nothing waits any more");
}

#[gpui::test]
fn calls_on_a_closed_or_unknown_thread_open_nothing(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (id, ws, cx) = closed_thread(&f, cx);

    // No agent runs for a closed thread, so an interrupt or an answer has nothing to reach.
    let (reply, answer) = flume::bounded(1);
    ws.update(cx, |ws, cx| ws.remote_interrupt(id, reply, cx));
    assert_eq!(answer_of(&answer, cx).map_err(|e| e.code), Err(ErrorCode::NotFound));
    let (reply, answer) = flume::bounded(1);
    ws.update_in(cx, |ws, window, cx| {
        ws.remote_answer(id, "req-1", PermissionAnswer::AllowOnce, reply, window, cx)
    });
    assert_eq!(answer_of(&answer, cx).map_err(|e| e.code), Err(ErrorCode::NotFound));

    let answer = send(&ws, id + 100, "hello", cx);
    assert_eq!(answer_of(&answer, cx).map_err(|e| e.code), Err(ErrorCode::NotFound));
    // A side chat isn't listed to clients either, so a guessed id can't start one.
    let side = {
        let mut store = f.store.lock().expect("lock");
        let parent = store.thread(id).expect("read").expect("row");
        let new = skyelab_store::NewThread {
            project_id: parent.project_id,
            title: "side",
            cwd: &parent.cwd,
            account_id: &parent.account_id,
            status: "exited",
        };
        store.create_side_chat(&new, id, "ctx").expect("side chat").id
    };
    let answer = send(&ws, side, "hello", cx);
    assert_eq!(answer_of(&answer, cx).map_err(|e| e.code), Err(ErrorCode::NotFound));
    for id in [id, id + 100, side] {
        assert!(views_of(id, cx).is_empty(), "no view for {id}");
    }
}

/// A thread a client started keeps running when every window closes: the hidden hub serves the client's calls on it,
/// and its events keep reaching the store the client reads them from.
#[gpui::test]
fn a_client_started_thread_outlives_its_window(cx: &mut TestAppContext) {
    let (r, vcx) = super::manage_harness::rig(cx);
    let (reply, answer) = flume::bounded(1);
    r.ws.update_in(vcx, |ws, window, cx| {
        let gate = skyelab_daemon::CallGate::default();
        ws.remote_start(r.project, "cut", Default::default(), (reply, gate), window, cx)
    });
    wait_until(vcx, "the start's answer", |_| !answer.is_empty());
    let id = answer.try_recv().expect("answered").expect("started");
    let view = views_of(id, vcx).pop().expect("its view");
    wait_until(vcx, "the reply to stream", |cx| {
        view.read_with(cx, |v, _| v.items.iter().any(|i| matches!(i, Item::Text(_))))
    });

    TestAppContext::update(vcx, background::enter);
    vcx.run_until_parked();
    assert!(TestAppContext::update(vcx, |cx| windows::window_handles(cx).is_empty()));
    let hub = super::background_keep_test::hidden_hub(vcx).expect("the hidden hub");
    let mut hcx = VisualTestContext::from_window(hub, cx);
    let hub_ws = hcx.update(|_, cx| windows::hub_workspace(cx)).expect("a hub").1;
    assert_eq!(views_of(id, &mut hcx), vec![view.clone()], "the same view lives on");
    assert!(view.read_with(&hcx, |v, _| v.session.is_some()), "its agent still runs");

    let events = || r.f.store.lock().expect("lock").events_since(id, 0).expect("events").len();
    let before = events();
    let (reply, answer) = flume::bounded(1);
    hub_ws.update(&mut hcx, |ws, cx| ws.remote_interrupt(id, reply, cx));
    assert_eq!(answer_of(&answer, &mut hcx), Ok(()), "the hub reached the agent");
    wait_until(&mut hcx, "the cut turn's events in the store", |_| events() > before);
}

/// Branch switching from another device (1.14).
#[path = "remote_switch_test.rs"]
mod switch;
