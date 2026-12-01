//! A new thread's sidebar row times its fade on the animation's clock (#166): a row first drawn after its fade's
//! window ran out on the executor's clock just shows, however little real time passed.

use super::threads_test::{fixture, open_workspace, project_thread, setup, type_and_send, wait_done};
use super::ToggleSidebar;
use super::timeline_smooth_follow_test::settle;
use gpui::TestAppContext;
use std::time::Duration;

#[gpui::test]
fn a_row_first_drawn_after_its_fade_window_just_shows(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    cx.update(|_, cx| cx.set_reduce_motion(false));
    let thread = project_thread(&f, &ws, cx);
    type_and_send(&thread, cx);
    wait_done(&thread, cx);
    cx.run_until_parked();
    let mut started = thread
        .read_with(cx, |t, _| t.thread.clone())
        .expect("the thread is stored");
    started.id += 1000;
    let row: &'static str = format!("row-thread-{}", started.id).leak();
    // Started while the sidebar is hidden, which shows it again once the fade's window passed on the executor's
    // clock: barely any real time later.
    cx.dispatch_action(ToggleSidebar);
    settle(cx);
    ws.update(cx, |ws, cx| ws.thread_started(&started, cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds(row).is_none(), "the hidden sidebar drew the row");
    cx.executor().advance_clock(crate::ui::motion::FADE_FAST * 4);
    cx.dispatch_action(ToggleSidebar);
    cx.run_until_parked();
    let first = cx.debug_bounds(row).expect("the new row").top();
    cx.executor().advance_clock(Duration::from_millis(500));
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    let later = cx.debug_bounds(row).expect("the new row").top();
    assert_eq!(first, later, "FADED_LATE: the row drew mid-fade on real time's say");
}
