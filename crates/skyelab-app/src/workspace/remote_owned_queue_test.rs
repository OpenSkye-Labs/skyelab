//! The per-thread queue: a view whose load failed doesn't wedge the thread, a closing window hands queued follow-ups
//! to the window that serves calls next, and a follow-up that can't go in hears why within the delivery wait.

use super::remote_owned_test::{answer_of, closed_thread, send, views_of};
use super::thread::ThreadView;
use super::thread_model::Item;
use super::threads_test::resume::stopped_thread;
use super::threads_test::{fixture, setup, wait_until};
use super::*;
use gpui::TestAppContext;
use skyelab_protocol::RpcError;

#[gpui::test]
fn a_background_view_that_cant_continue_closes_so_a_retry_reloads(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (id, ws, cx) = closed_thread(&f, cx);
    let row = f.store.lock().expect("lock").thread(id).expect("read").expect("row");
    let session = row.agent_session_id.clone();
    // A background view whose fresh row says it can't continue (as a load that went wrong leaves it).
    f.store.lock().expect("lock").set_agent_session_id(id, None).expect("clear");
    ws.update_in(cx, |ws, window, cx| {
        let (config, backend) = (ws.config.clone(), ws.backend.clone());
        let view = cx.new(|cx| ThreadView::open(row, config, backend, window, cx));
        ws.add_thread_tab(view, false, window, cx);
    });
    let view = views_of(id, cx).pop().expect("the background view");
    wait_until(cx, "the fresh row", |cx| {
        view.read_with(cx, |v, _| v.thread.as_ref().is_some_and(|t| t.agent_session_id.is_none()))
    });

    let answer = send(&ws, id, "again", cx);
    assert!(answer_of(&answer, cx).is_err(), "refused: it can't continue");
    cx.run_until_parked();
    assert!(views_of(id, cx).is_empty(), "the failed background view closed");

    // The cause went away: the next follow-up loads the thread afresh and goes in.
    let store = f.store.lock().expect("lock");
    store.set_agent_session_id(id, session.as_deref()).expect("restore");
    drop(store);
    let answer = send(&ws, id, "again", cx);
    assert_eq!(answer_of(&answer, cx), Ok(()));
}

#[gpui::test]
fn a_queued_follow_up_survives_its_window_closing(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (id, ws, vcx) = closed_thread(&f, cx);
    let answer = send(&ws, id, "again", vcx);
    // Every window closes before the thread is even read; the hidden hub serves the calls from here on.
    TestAppContext::update(vcx, background::enter);
    cx.run_until_parked();
    let hub = TestAppContext::update(cx, |cx| {
        cx.windows().into_iter().find(|w| windows::is_hidden(*w, cx))
    });
    let mut hcx = gpui::VisualTestContext::from_window(hub.expect("the hidden hub"), cx);
    assert_eq!(answer_of(&answer, &mut hcx), Ok(()), "the hub took it over");
    assert_eq!(views_of(id, &mut hcx).len(), 1, "one view, on the hub");
}

#[gpui::test]
fn a_follow_up_that_cant_go_in_hears_why_in_time(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (id, ws, cx) = closed_thread(&f, cx);
    let answer = send(&ws, id, "first", cx);
    assert_eq!(answer_of(&answer, cx), Ok(()));
    let view = views_of(id, cx).pop().expect("the view");
    // A launch that never ends (as a stuck one would): follow-ups queue behind it.
    view.update(cx, |v, _| v.starting = true);
    let second = send(&ws, id, "second", cx);
    cx.run_until_parked();
    assert!(second.is_empty(), "queued while the agent starts");
    cx.executor().advance_clock(std::time::Duration::from_secs(21));
    let late = answer_of(&second, cx).expect_err("not taken");
    assert!(late.message.contains("in time"), "{}", late.message);

    // A queued follow-up whose thread closes meanwhile says so.
    let third = send(&ws, id, "third", cx);
    cx.run_until_parked();
    ws.update_in(cx, |ws, window, cx| ws.close_thread(&view, window, cx));
    cx.executor().advance_clock(std::time::Duration::from_secs(1));
    let closed = answer_of(&third, cx).expect_err("not taken");
    assert!(closed.message.contains("tab closed"), "{}", closed.message);
}

/// Two follow-ups to a closed thread, the second arriving while the first still opens it: both go in, in order.
#[gpui::test]
fn a_second_follow_up_while_the_background_view_loads_is_not_refused(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (row, ws, cx) = stopped_thread(&f, cx);
    let view = ws.read_with(cx, |ws, cx| ws.open_view(row.id, cx)).expect("its tab");
    ws.update_in(cx, |ws, window, cx| ws.close_thread(&view, window, cx));
    cx.run_until_parked();
    let id = row.id;
    let (r1, a1) = flume::bounded::<Result<(), RpcError>>(1);
    let (r2, a2) = flume::bounded::<Result<(), RpcError>>(1);
    ws.update_in(cx, |ws, window, cx| {
        ws.remote_send(id, "first", Default::default(), (r1, Default::default()), window, cx);
        ws.remote_send(id, "second", Default::default(), (r2, Default::default()), window, cx);
    });
    wait_until(cx, "both answers", |_| !a1.is_empty() && !a2.is_empty());
    assert_eq!(a1.try_recv().expect("answered"), Ok(()), "first");
    let second = a2.try_recv().expect("answered");
    assert!(second.is_ok(), "second follow-up refused: {second:?}");
    let view = ws.read_with(cx, |ws, cx| ws.live_view(id, cx)).expect("its view");
    let prompts: Vec<String> = view.read_with(cx, |v, _| {
        v.items.iter().filter_map(|i| match i {
            Item::Prompt(p) => Some(p.to_string()),
            _ => None,
        }).collect()
    });
    let at = |p: &str| prompts.iter().position(|x| x == p).unwrap_or(usize::MAX);
    assert!(at("first") < at("second"), "sent in arrival order: {prompts:?}");
}
