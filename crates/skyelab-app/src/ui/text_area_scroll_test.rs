//! Own UI kit, stage 6b, criterion 6: past its maximum rows the field scrolls under the wheel, and a wheel it can't
//! use (nothing to scroll) is left to the page around it.

use super::text_area_harness::{Engine, Spec, bounds_of, box_bounds, open, to_start};
use gpui::{ScrollDelta, ScrollEvent, TestAppContext, TouchPhase, point, px};

fn lines(n: usize) -> String {
    (1..=n)
        .map(|i| format!("line {i}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn wheel(vcx: &mut gpui::VisualTestContext, at: gpui::Point<gpui::Pixels>, dy: f32) {
    vcx.simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
        modifiers: gpui::Modifiers::default(),
        touch_phase: TouchPhase::Moved,
        ..ScrollEvent::default()
    });
    vcx.run_until_parked();
}

#[gpui::test]
fn the_wheel_scrolls_a_full_field(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, &lines(10)));
    vcx.simulate_keystrokes(to_start());
    let whole = box_bounds(vcx);
    let before = bounds_of(&view, vcx, 0..1);
    let wheels = view.read_with(vcx, |a, _| a.wheels.clone());
    wheels.set(0);
    wheel(vcx, whole.center(), -30.);
    let after = bounds_of(&view, vcx, 0..1);
    assert_eq!(
        after.top(),
        before.top() - px(30.),
        "the text moved up 30 px"
    );
    let input = super::text_area_harness::ours(&view, vcx);
    assert_eq!(
        input.read_with(vcx, |i, _| i.cursor()),
        0,
        "the caret stayed"
    );
    assert_eq!(wheels.get(), 0, "the field used the wheel");
}

#[gpui::test]
fn a_wheel_with_nothing_to_scroll_goes_to_the_page(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, &lines(3)));
    let whole = box_bounds(vcx);
    let wheels = view.read_with(vcx, |a, _| a.wheels.clone());
    wheels.set(0);
    wheel(vcx, whole.center(), -30.);
    assert_eq!(wheels.get(), 1, "the page got the wheel");
}
