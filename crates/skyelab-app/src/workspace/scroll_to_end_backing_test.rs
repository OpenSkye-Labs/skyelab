//! #188 item 5: the Scroll to end pill sits on a backing as wide as the timeline lane and taller than the pill, so
//! the reply text beside it dissolves into the page instead of running into the pill (GPUI has no backdrop blur
//! for T3's glass pill).

use super::timeline_smooth_follow_test::{frame, running_thread, settle, wheel};
use gpui::{Bounds, Pixels, TestAppContext, VisualTestContext};
use std::time::Duration;

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} is drawn"))
}

#[gpui::test]
fn the_scroll_to_end_pill_sits_on_a_backing_across_the_lane(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    wheel(&view, 600., cx);
    settle(cx);
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.run_until_parked();
    frame(cx);
    let pill = bounds(cx, "scroll-to-end");
    let backing = bounds(cx, "scroll-to-end-backing");
    assert!(backing.top() < pill.top() && backing.bottom() >= pill.bottom(), "taller than the pill: {backing:?} {pill:?}");
    assert!(
        backing.left() < pill.left() && backing.right() > pill.right() && backing.size.width >= pill.size.width * 2.,
        "across the lane, not only behind the pill: {backing:?} {pill:?}"
    );
    // Painted, not only laid out: a quad fills the band (in device pixels).
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let scale = cx.update(|window, _| window.scale_factor());
    let near = |a: f32, b: Pixels| (a - f32::from(b) * scale).abs() < 1.;
    let painted = cx.update(|window, _| {
        window.painted_quads().iter().any(|q| {
            let b = q.bounds;
            near(b.origin.y.0, backing.top())
                && near(b.size.width.0, backing.size.width)
                && near(b.size.height.0, backing.size.height)
        })
    });
    assert!(painted, "the band paints a fill behind the pill: {backing:?}");
}
