//! A reply's fade-in ends on the animation's clock (PR #161 left `first_draw_of_new` reading `Instant::elapsed`): a row
//! first drawn after the arrival window passed on the executor's clock is no longer new, however little real time
//! passed, and one drawn inside it is.

use super::thread_items::ItemsView as _;
use super::threads_test::{fixture, open_workspace, project_thread, setup, type_and_send, wait_done};
use crate::ui::motion::Appeared;
use gpui::TestAppContext;
use std::time::Duration;

#[gpui::test]
fn a_new_row_counts_as_new_only_inside_its_window_on_the_animation_clock(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    type_and_send(&thread, cx);
    wait_done(&thread, cx);
    let at = thread.read_with(cx, |t, _| t.appeared.expect("the turn added rows").0);
    let fresh = |cx: &mut gpui::VisualTestContext| {
        thread.update(cx, |t, cx| {
            t.timeline.drawn.borrow_mut().clear();
            t.first_draw_of_new(at, cx)
        })
    };

    thread.update(cx, |t, cx| t.appeared = Some((at, Appeared::now(cx))));
    assert!(fresh(cx), "precondition: a row drawn as it arrives is new");
    cx.executor().advance_clock(Duration::from_secs(2));
    assert!(!fresh(cx), "FADED_LATE: a row first drawn 2 s later on the animation's clock still faded in");
}
