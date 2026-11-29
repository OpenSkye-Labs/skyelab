//! Stop on a thread whose last turn was interrupted (agent idle) adds no second, made-up turn end, and stores the
//! thread interrupted.

use super::threads_test::{fixture, open_workspace, project_thread, setup, type_and_send, wait_done};
use gpui::TestAppContext;

#[gpui::test]
fn stop_after_an_interrupt_adds_no_phantom_turn_end(cx: &mut TestAppContext) {
    use super::thread::{Interrupt, Stop};
    use super::thread_model::Item;
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    type_and_send(&thread, cx);
    wait_done(&thread, cx);
    thread.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.simulate_input("cut");
    cx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-enter"
    } else {
        "ctrl-enter"
    });
    cx.run_until_parked();
    super::threads_test::wait_until(cx, "the reply streaming", |cx| {
        thread.read_with(cx, |t, _| t.items.iter().any(|i| matches!(i, Item::Live { .. })))
    });
    thread.update_in(cx, |t, window, cx| t.interrupt(&Interrupt, window, cx));
    let dones = |cx: &mut gpui::VisualTestContext| {
        thread.read_with(cx, |t, _| {
            t.items.iter().filter(|i| matches!(i, Item::Done { .. })).count()
        })
    };
    super::threads_test::wait_until(cx, "the interrupted turn's end", |cx| dones(cx) == 2);
    assert!(
        thread.read_with(cx, |t, _| t.session.is_some()),
        "the agent is still alive and idle"
    );
    thread.update_in(cx, |t, window, cx| t.stop(&Stop, window, cx));
    super::threads_test::wait_until(cx, "the agent stopped", |cx| {
        thread.read_with(cx, |t, _| t.session.is_none())
    });
    cx.run_until_parked();
    assert_eq!(dones(cx), 2, "phantom turn end after Stop");
    let id = thread.read_with(cx, |t, _| t.thread.as_ref().expect("row").id);
    super::threads_test::wait_until(cx, "interrupted stored", |_| {
        f.store.lock().expect("lock").thread(id).expect("read").expect("row").status
            == "interrupted"
    });
}
