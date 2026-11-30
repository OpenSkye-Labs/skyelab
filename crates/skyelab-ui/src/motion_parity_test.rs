//! Acceptance (own UI kit 8a): our `ui::motion::spring` / `transition` draw what the old kit's did, frame by frame,
//! through the paths the app reaches (a run to rest, a retarget mid-flight and back again, a drag with travel off, a
//! hover reversed mid-fade and reversed again). Theirs is frozen (stage 8j-1, `tests/frozen/`).

use super::motion::{self, Transition};
use gpui::{Context, IntoElement, Pixels, Render, TestAppContext, VisualTestContext, Window, px};
use std::{cell::RefCell, rc::Rc, time::Duration};

#[derive(Default)]
struct Drawn {
    ours: Vec<(f32, f32)>,
}

struct Probe {
    to: Pixels,
    fade_to: f32,
    travel: bool,
    epsilon: f32,
    drawn: Rc<RefCell<Drawn>>,
}

impl Render for Probe {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ours_spring = motion::SPRING
            .with_epsilon(self.epsilon)
            .with_travel(self.travel);
        let s = motion::spring("ours", self.to, ours_spring, window, cx);
        let policy = Transition::new(motion::FADE_FAST).ease(motion::ease_out_quad_bezier);
        let f = motion::transition("ours-fade", self.fade_to, policy, window, cx);
        self.drawn.borrow_mut().ours.push((f32::from(s), f));
        gpui::Empty
    }
}

/// A script step: `gap` after the last draw (a retarget lands on the next frame, as in the app), set the targets,
/// then draw this many frames, `gap` apart (uneven gaps: real frames don't keep 16 ms).
struct Step {
    to: f32,
    fade_to: f32,
    travel: bool,
    frames: usize,
    gap: u64,
}

fn run(cx: &mut TestAppContext, epsilon: f32, steps: &[Step]) {
    cx.update(|cx| cx.set_reduce_motion(false));
    let drawn = Rc::new(RefCell::new(Drawn::default()));
    let (view, cx): (_, &mut VisualTestContext) = cx.add_window_view({
        let drawn = drawn.clone();
        move |_, _| Probe {
            to: px(0.),
            fade_to: 0.,
            travel: true,
            epsilon,
            drawn,
        }
    });
    cx.run_until_parked();
    for step in steps {
        let gap = Duration::from_millis(step.gap);
        cx.executor().advance_clock(gap);
        view.update(cx, |p, cx| {
            p.to = px(step.to);
            p.fade_to = step.fade_to;
            p.travel = step.travel;
            cx.notify();
        });
        cx.run_until_parked();
        for _ in 0..step.frames {
            cx.executor().advance_clock(gap);
            cx.update(|window, cx| window.simulate_next_frame(cx));
            cx.run_until_parked();
        }
    }
    let d = drawn.borrow();
    // The spring frame exactly; the fade within 1e-4 of theirs.
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for (n, o) in d.ours.iter().enumerate() {
        record.check(format!("draw {n} spring"), format!("{:?}", o.0));
        record.check_close(format!("draw {n} fade"), o.1.to_string(), 1e-4);
    }
    record.finish();
}

/// The app's pixel springs (`SPRING_PX`: the switch thumb, a closing dock, the update pill): to rest, sent back
/// after three frames, sent on again, and dragged with travel off then released.
#[gpui::test]
fn pixel_spring_matches_the_old_kit(cx: &mut TestAppContext) {
    let s = |to: f32, travel: bool, frames: usize, gap: u64| Step {
        to,
        fade_to: 0.,
        travel,
        frames,
        gap,
    };
    run(
        cx,
        0.5,
        &[
            s(100., true, 20, 16),
            s(0., true, 3, 7),
            s(100., true, 2, 25),
            s(40., true, 30, 16),
            s(260., false, 2, 33),
            s(300., false, 1, 16),
            s(0., true, 30, 11),
        ],
    );
}

/// The default tolerance (`SPRING`, 0.001) over a 0..1 range, where settling takes many more frames.
#[gpui::test]
fn unit_spring_matches_the_old_kit(cx: &mut TestAppContext) {
    let s = |to: f32, frames: usize, gap: u64| Step {
        to,
        fade_to: 0.,
        travel: true,
        frames,
        gap,
    };
    run(cx, 0.001, &[s(1., 5, 16), s(0., 4, 9), s(1., 60, 21)]);
}

/// The dock handle's pill (`FADE_FAST`, ease-out quad bezier): a hover run to the end, a hover left mid-fade (the
/// CSS reversal, shortened), that reversal reversed again, and a retarget that is not a reversal.
#[gpui::test]
fn transition_matches_the_old_kit(cx: &mut TestAppContext) {
    let f = |fade_to: f32, frames: usize, gap: u64| Step {
        to: 0.,
        fade_to,
        travel: true,
        frames,
        gap,
    };
    run(
        cx,
        0.5,
        &[
            f(1., 9, 16),
            f(0., 3, 16),
            f(1., 2, 7),
            f(0., 1, 25),
            f(0.5, 9, 16),
            f(1., 1, 33),
            f(0., 9, 16),
        ],
    );
}

/// The curve itself, sampled finely.
#[test]
fn ease_out_quad_bezier_matches_the_old_kit() {
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for i in 0..=1000 {
        let t = i as f32 / 1000.;
        record.check_close(i, motion::ease_out_quad_bezier(t).to_string(), 1e-5);
    }
    record.finish();
}

/// Our `Spring` prints as the old kit's.
#[test]
fn spring_debug_matches_the_old_kit() {
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    record.check("SPRING", format!("{:?}", motion::SPRING));
    record.check("SPRING_PX", format!("{:?}", motion::SPRING_PX));
    record.finish();
}
