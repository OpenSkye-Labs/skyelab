//! Acceptance (#101): a toast that hides fades out over `motion::FADE` instead of vanishing in one frame, then draws
//! nothing; under Reduce Motion it goes at once.

use super::motion;
use super::toast::{self, AUTOHIDE, Toast};
use gpui::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div,
};
use std::time::Duration;

struct Host;
impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().children(toast::layer(window, cx))
    }
}

fn host(cx: &mut TestAppContext, reduce: bool) -> &mut VisualTestContext {
    cx.update(|cx| {
        super::install_theme(cx).expect("every theme file parses");
        cx.set_reduce_motion(reduce);
    });
    let (_, cx) = cx.add_window_view(|_, _| Host);
    cx.update(|window, _| window.activate_window());
    cx
}

/// How long the window keeps asking for frames, stepping 10 ms a frame.
fn moving_for(cx: &mut VisualTestContext) -> Duration {
    let step = Duration::from_millis(10);
    let mut t = Duration::ZERO;
    for _ in 0..100 {
        let n = cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.run_until_parked();
        if n == 0 {
            return t;
        }
        cx.executor().advance_clock(step);
        t += step;
    }
    panic!("never settled");
}

/// A shown toast, settled, then stepped 10 ms at a time to the moment it hides (it no longer lists as shown).
fn hidden(cx: &mut VisualTestContext) {
    cx.update(|window, cx| toast::push(window, Toast::info("hello"), cx));
    cx.run_until_parked();
    moving_for(cx);
    to_hide(cx);
}

fn to_hide(cx: &mut VisualTestContext) {
    cx.executor().advance_clock(AUTOHIDE - Duration::from_millis(500));
    cx.run_until_parked();
    for _ in 0..200 {
        if cx.update(|window, cx| toast::shown(window, cx)).is_empty() {
            return;
        }
        step(cx);
    }
    panic!("the toast never hid");
}

/// The most opaque background painted in the window (the toast is all the host draws).
fn ink(cx: &mut VisualTestContext) -> f32 {
    cx.update(|window, _| {
        window
            .painted_quads()
            .iter()
            .filter_map(|q| q.background.as_solid().map(|c| c.a))
            .fold(0., f32::max)
    })
}

/// One 10 ms frame.
fn step(cx: &mut VisualTestContext) -> usize {
    cx.executor().advance_clock(Duration::from_millis(10));
    let n = cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    n
}

#[gpui::test]
fn a_hidden_toast_fades_out_then_draws_nothing(cx: &mut TestAppContext) {
    let cx = host(cx, false);
    cx.update(|window, cx| toast::push(window, Toast::info("hello"), cx));
    cx.run_until_parked();
    moving_for(cx);
    let shown = ink(cx);
    assert!(shown > 0., "the toast drew nothing");
    to_hide(cx);
    // Halfway through the fade-out it is still drawn, at less ink.
    let mut inks = vec![ink(cx)];
    for _ in 0..(motion::FADE.as_millis() / 20) {
        step(cx);
        inks.push(ink(cx));
    }
    let mid = *inks.last().expect("frames");
    assert!(mid > 0. && mid < shown * 0.9, "not fading out halfway: {inks:?} from {shown}");
    let t = moving_for(cx);
    assert!(t <= motion::FADE, "the fade-out ran on for {t:?} more");
    assert_eq!(ink(cx), 0., "still drawn after the fade-out");
    assert_eq!(moving_for(cx), Duration::ZERO, "frames after the fade-out");
}

#[gpui::test]
fn under_reduce_motion_a_hidden_toast_goes_at_once(cx: &mut TestAppContext) {
    let cx = host(cx, true);
    hidden(cx);
    assert!(moving_for(cx) <= Duration::from_millis(10));
    assert_eq!(ink(cx), 0., "still drawn");
}
