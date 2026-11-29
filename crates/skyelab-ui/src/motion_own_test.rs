//! Acceptance (own UI kit 8a): SkyeLab's own spring and transition in `ui::motion`. The numbers are Rex's spring
//! (critically damped, response 153 ms) and the ease-out quad bezier over `FADE_FAST`, worked out by hand; they equal
//! what gpui-base's `spring` / `transition` drew before 8a (`motion_parity_test.rs` compares the two frame by frame
//! while gpui-base is still a dependency), so they stay as the guard once it leaves.

use super::motion::{self, Spring, Transition};
use gpui::{Context, IntoElement, Pixels, Render, TestAppContext, VisualTestContext, Window, px};
use std::{cell::RefCell, rc::Rc, time::Duration};

const FRAME: Duration = Duration::from_millis(16);

struct Probe {
    spring_to: Pixels,
    spring: Spring,
    fade_to: f32,
    springs: Rc<RefCell<Vec<Pixels>>>,
    fades: Rc<RefCell<Vec<f32>>>,
}

impl Render for Probe {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = motion::spring("probe-spring", self.spring_to, self.spring, window, cx);
        let policy = Transition::new(motion::FADE_FAST).ease(motion::ease_out_quad_bezier);
        let f = motion::transition("probe-fade", self.fade_to, policy, window, cx);
        self.springs.borrow_mut().push(s);
        self.fades.borrow_mut().push(f);
        gpui::Empty
    }
}

struct Rig {
    view: gpui::Entity<Probe>,
    springs: Rc<RefCell<Vec<Pixels>>>,
    fades: Rc<RefCell<Vec<f32>>>,
}

fn rig(cx: &mut TestAppContext, reduce: bool) -> (Rig, &mut VisualTestContext) {
    cx.update(|cx| cx.set_reduce_motion(reduce));
    let springs = Rc::new(RefCell::new(Vec::new()));
    let fades = Rc::new(RefCell::new(Vec::new()));
    let (view, cx) = cx.add_window_view({
        let (springs, fades) = (springs.clone(), fades.clone());
        move |_, _| Probe {
            spring_to: px(0.),
            spring: motion::SPRING_PX,
            fade_to: 0.,
            springs,
            fades,
        }
    });
    cx.run_until_parked();
    (
        Rig {
            view,
            springs,
            fades,
        },
        cx,
    )
}

impl Rig {
    fn set(&self, cx: &mut VisualTestContext, f: impl FnOnce(&mut Probe)) {
        self.view.update(cx, |p, cx| {
            f(p);
            cx.notify();
        });
        cx.run_until_parked();
    }
    /// A retarget as the app makes one: a click marks the window dirty and the next frame draws it, 16 ms after the
    /// last draw, so the value first moves over that gap toward the old target.
    fn retarget(&self, cx: &mut VisualTestContext, f: impl FnOnce(&mut Probe)) {
        cx.executor().advance_clock(FRAME);
        self.set(cx, f);
    }
    fn spring(&self) -> f32 {
        f32::from(*self.springs.borrow().last().expect("drawn"))
    }
    fn fade(&self) -> f32 {
        *self.fades.borrow().last().expect("drawn")
    }
}

/// One 16 ms frame: the clock moves, the frame callbacks run, the view draws. Returns how many callbacks asked for it.
fn frame(cx: &mut VisualTestContext) -> usize {
    frame_after(cx, FRAME)
}

/// A frame `gap` after the last: displays and a busy main thread don't keep 16 ms, so the motion must use real time.
fn frame_after(cx: &mut VisualTestContext, gap: Duration) -> usize {
    cx.executor().advance_clock(gap);
    let n = cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    n
}

fn near(got: f32, want: f32, tol: f32, what: &str) {
    assert!((got - want).abs() <= tol, "{what}: got {got}, want {want}");
}

/// 0 → 100 px on `SPRING_PX`: 100·(1 − (1 + ωt)·e^(−ωt)) with ω = 2π / 153 ms, sampled at the real elapsed time (the
/// first two frames come 7 and 25 ms apart), at rest (within 0.5 px and 20.5 px/s) at 192 ms, exactly on the target,
/// and no frame asked for after that.
#[gpui::test]
fn spring_rides_rex_curve_frame_by_frame(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, false);
    rig.set(cx, |p| p.spring_to = px(100.));
    near(
        rig.spring(),
        0.,
        0.,
        "the retarget frame starts where the spring rested",
    );
    let ms = Duration::from_millis;
    assert!(frame_after(cx, ms(7)) > 0, "the first frame was asked for");
    near(rig.spring(), 3.4192, 0.01, "7 ms");
    frame_after(cx, ms(25));
    near(rig.spring(), 37.8175, 0.01, "32 ms");
    let want = [
        58.6141, 73.8025, 83.9607, 90.4109, 94.3685, 96.7382, 98.1316, 98.9394, 99.4025,
    ];
    for (k, w) in want.iter().enumerate() {
        assert!(
            frame(cx) > 0,
            "the frame at {} ms was asked for",
            48 + 16 * k
        );
        near(rig.spring(), *w, 0.01, &format!("{} ms", 48 + 16 * k));
    }
    assert!(frame(cx) > 0, "the frame at 192 ms was asked for");
    assert_eq!(rig.spring(), 100., "192 ms settles exactly on the target");
    assert_eq!(frame(cx), 0, "a settled spring asks for no frame");
}

/// Sent back to 0 after three frames, the retarget draws 16 ms later: over that gap the spring still moves toward the
/// old target (73.80 px at 64 ms, 779 px/s upward), then it turns, falls without passing 0 and ends exactly on it. A
/// spring that stepped toward the new target over the gap would draw 59.70; one restarted from rest, 63.39 next.
#[gpui::test]
fn spring_retargeted_mid_flight_keeps_its_velocity(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, false);
    rig.set(cx, |p| p.spring_to = px(100.));
    for _ in 0..3 {
        frame(cx);
    }
    rig.retarget(cx, |p| p.spring_to = px(0.));
    near(rig.spring(), 73.8025, 0.01, "the retarget frame");
    let want = [
        69.8581, 52.5934, 35.7543, 22.9357, 14.1709, 8.5286, 5.0341, 2.9273,
    ];
    for (k, w) in want.iter().enumerate() {
        frame(cx);
        near(
            rig.spring(),
            *w,
            0.01,
            &format!("frame {} after the retarget", k + 1),
        );
    }
    let mut last = rig.spring();
    for _ in 0..40 {
        if frame(cx) == 0 {
            break;
        }
        let now = rig.spring();
        assert!(
            now <= last && now >= 0.,
            "falls to 0 without passing it: {last} then {now}"
        );
        last = now;
    }
    assert_eq!(rig.spring(), 0., "ends exactly on the target");
    assert_eq!(frame(cx), 0, "and asks for no frame");
}

/// `with_travel(false)` (a dock being dragged) adopts each target at once and asks for no frame; travel then starts
/// from the value the drag left, not from where the spring was before it.
#[gpui::test]
fn spring_without_travel_adopts_target_then_resumes(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, false);
    rig.set(cx, |p| {
        p.spring = motion::SPRING_PX.with_travel(false);
        p.spring_to = px(100.);
    });
    assert_eq!(rig.spring(), 100., "no travel: the target at once");
    assert_eq!(frame(cx), 0, "no travel asks for no frame");
    rig.retarget(cx, |p| {
        p.spring = motion::SPRING_PX;
        p.spring_to = px(0.);
    });
    assert_eq!(rig.spring(), 100., "travel starts from the dragged value");
    frame(cx);
    near(rig.spring(), 100. - 14.1026, 0.01, "first frame of travel");
}

/// 0 → 1 over `FADE_FAST` (100 ms) on the ease-out quad bezier (0.25, 0.46, 0.45, 0.94): finished on the first frame
/// at or past 100 ms, exactly 1, then no frame.
#[gpui::test]
fn transition_eases_out_over_fade_fast(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, false);
    rig.set(cx, |p| p.fade_to = 1.);
    assert_eq!(rig.fade(), 0., "the retarget frame starts at the old value");
    let want = [0.2982, 0.5602, 0.75221, 0.87891, 0.95545, 0.99481];
    for (k, w) in want.iter().enumerate() {
        assert!(frame(cx) > 0, "frame {} was asked for", k + 1);
        near(rig.fade(), *w, 1e-3, &format!("{} ms", 16 * (k + 1)));
    }
    frame(cx);
    assert_eq!(rig.fade(), 1., "112 ms: done, exactly on the target");
    assert_eq!(frame(cx), 0, "a finished transition asks for no frame");
}

/// Sent back after three frames, the reversal draws 16 ms later, at 64 ms (0.879 of the way): the fade returns in
/// 0.879 × 100 ms, as a CSS transition reversal does: done 96 ms after it, still moving at 80. A fade that reversed
/// from its last drawn value (0.752) instead of sampling at 64 ms would start lower and end sooner.
#[gpui::test]
fn transition_reversed_mid_flight_returns_in_shortened_time(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, false);
    rig.set(cx, |p| p.fade_to = 1.);
    for _ in 0..3 {
        frame(cx);
    }
    rig.retarget(cx, |p| p.fade_to = 0.);
    near(
        rig.fade(),
        0.87891,
        1e-3,
        "the reversal starts where the fade is at 64 ms",
    );
    for (k, w) in [0.58207, 0.33369, 0.16555, 0.06471, 0.01237]
        .iter()
        .enumerate()
    {
        frame(cx);
        near(
            rig.fade(),
            *w,
            1e-3,
            &format!("{} ms into the return", 16 * (k + 1)),
        );
    }
    frame(cx);
    assert_eq!(rig.fade(), 0., "96 ms: back, exactly on the start");
    assert_eq!(frame(cx), 0, "and asks for no frame");
}

/// Reduce Motion draws every end state at once: neither the spring nor the transition asks for a frame.
#[gpui::test]
fn reduce_motion_draws_end_states(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, true);
    rig.set(cx, |p| {
        p.spring_to = px(100.);
        p.fade_to = 1.;
    });
    assert_eq!(rig.spring(), 100.);
    assert_eq!(rig.fade(), 1.);
    assert_eq!(frame(cx), 0, "nothing moves under Reduce Motion");
}

/// The ease-out quad bezier starts at 0, ends at 1, never runs backwards and is 0.5602 at 32 %.
#[test]
fn ease_out_quad_bezier_is_the_css_curve() {
    assert_eq!(motion::ease_out_quad_bezier(0.), 0.);
    assert_eq!(motion::ease_out_quad_bezier(1.), 1.);
    near(motion::ease_out_quad_bezier(0.32), 0.5602, 1e-3, "32 %");
    let mut last = 0.;
    for i in 0..=1000 {
        let v = motion::ease_out_quad_bezier(i as f32 / 1000.);
        assert!(v >= last, "monotone at {i}");
        last = v;
    }
}

/// Our `Spring` prints as gpui-base's did, so the theme bridge's check (`motion_test.rs`, gpui-component's
/// `spring_control` against `motion::SPRING`) still compares like with like while the bridge lasts.
#[test]
fn spring_debug_matches_the_old_spelling() {
    assert_eq!(
        format!("{:?}", motion::SPRING),
        "Spring { response: 153ms, damping: 1.0, epsilon: 0.001, travel: true }"
    );
    assert_eq!(
        format!("{:?}", motion::SPRING_PX),
        "Spring { response: 153ms, damping: 1.0, epsilon: 0.5, travel: true }"
    );
}
