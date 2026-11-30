//! The page behind the floating stack hides the rows under it, so it takes presses, but the wheel over it still
//! scrolls the timeline.

use super::timeline_smooth_follow_test::{running_thread, settle};
use gpui::{Modifiers, ScrollDelta, ScrollEvent, TestAppContext, TouchPhase, point, px};

#[cfg(unix)]
#[gpui::test]
fn the_wheel_over_the_page_beside_the_composer_scrolls_the_timeline(cx: &mut TestAppContext) {
    let (_f, view, cx) = running_thread(cx);
    let card = cx.debug_bounds("composer-card").expect("the composer is drawn");
    let stack = cx.debug_bounds("composer-stack").expect("the composer floats");
    let beside = point(stack.left() - px(8.), card.center().y);
    let top = |cx: &mut gpui::VisualTestContext| {
        view.read_with(cx, |v, _| {
            let t = v.own_list().logical_scroll_top();
            (t.item_ix, t.offset_in_item)
        })
    };
    let before = top(cx);
    cx.simulate_event(ScrollEvent {
        position: beside,
        delta: ScrollDelta::Pixels(point(px(0.), px(200.))),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
        source: Default::default(),
    });
    cx.run_until_parked();
    settle(cx);
    assert_ne!(top(cx), before, "the wheel beside the composer scrolls the timeline");
}
