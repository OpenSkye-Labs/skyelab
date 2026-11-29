//! Review finding F2: a drag's auto-scroll starts again after an earlier tick loop ended without a mouse-up (the
//! button came up outside the window).

use super::markdown_select_app_test::{reply, show, tall_replies, view};
use gpui::{Modifiers, MouseButton, TestAppContext, point, px};
use std::time::Duration;

/// A drag past the top whose mouse-up is lost (the button came up outside the window, so the next move has none and
/// the tick loop ends), then a Shift-drag past the top held for four ticks: how far the timeline moved during it.
#[gpui::test]
fn a_shift_drag_after_a_lost_mouse_up_still_scrolls(cx: &mut TestAppContext) {
    let (one, cx) = view(cx, true);
    show(&one, cx, &tall_replies());
    let r = reply(cx);
    // Wheeled back a little first, so the top reply is cut off by the timeline's edge: an edge to scroll past.
    cx.simulate_event(gpui::ScrollEvent {
        position: r.center(),
        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(30.))),
        ..Default::default()
    });
    cx.run_until_parked();
    let r = reply(cx);
    let height = cx.update(|w, _| w.viewport_size().height);
    // In from the reply's left edge, clear of a reply footer's buttons (copy, time, fork).
    let from = point(r.left() + px(200.), height * 0.3);
    let past = point(r.left() + px(40.), px(2.));
    cx.simulate_mouse_move(from, None, Modifiers::none());
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(from + point(px(30.), px(60.)), Some(MouseButton::Left), Modifiers::none());
    cx.simulate_mouse_move(past, Some(MouseButton::Left), Modifiers::none());
    cx.executor().advance_clock(Duration::from_millis(16));
    cx.run_until_parked();
    cx.simulate_mouse_move(past, None, Modifiers::none());
    cx.executor().advance_clock(Duration::from_millis(50));
    cx.run_until_parked();
    let before = reply(cx).top();
    // Straight to the edge: a move through the middle would stop the old loop on its own.
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::shift());
    cx.simulate_mouse_move(past, Some(MouseButton::Left), Modifiers::shift());
    cx.run_until_parked();
    for _ in 0..4 {
        cx.executor().advance_clock(Duration::from_millis(16));
        cx.run_until_parked();
    }
    let after = reply(cx).top();
    cx.simulate_mouse_up(past, MouseButton::Left, Modifiers::shift());
    cx.run_until_parked();
    // The last reply drawn changes as the list scrolls, so its top moves either way.
    assert_ne!(after, before, "SHIFT_DRAG_NO_SCROLL: the timeline stayed put");
}
