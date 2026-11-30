//! A retargetable spring and a CSS-style transition, sampled while an element draws. Each value's state is keyed
//! element state, so a value that stops drawing starts fresh when it comes back.

use gpui::{App, ElementId, SpringConfig, SpringState, SpringTarget, Window};
use std::time::{Duration, Instant};

/// A critically damped spring (no overshoot), reaching its target in about `response` (the undamped period).
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    response: Duration,
    /// Always 1; kept so `Debug` prints as the old kit's did (`spring_debug_matches_the_old_spelling`).
    damping: f32,
    epsilon: f32,
    travel: bool,
}

impl Spring {
    pub const fn new(response: Duration) -> Self {
        Self {
            response,
            damping: 1.0,
            epsilon: 0.001,
            travel: true,
        }
    }

    /// How close (in the target's own units) counts as at rest.
    pub const fn with_epsilon(mut self, epsilon: f32) -> Self {
        assert!(
            epsilon.is_finite() && epsilon > 0.0,
            "a positive, finite epsilon"
        );
        self.epsilon = epsilon;
        self
    }

    /// `false` adopts each target at once (a value the pointer drags must not lag it); travel resumes from there.
    pub const fn with_travel(mut self, travel: bool) -> Self {
        self.travel = travel;
        self
    }

    pub const fn epsilon(self) -> f32 {
        self.epsilon
    }

    pub const fn response(self) -> Duration {
        self.response
    }

    pub const fn travel(self) -> bool {
        self.travel
    }

    /// The spring as gpui steps it, for motion that keeps its own state (the timeline's glide).
    pub fn config(self) -> SpringConfig {
        let w = std::f32::consts::TAU / self.response.as_secs_f32();
        SpringConfig::new(w * w, 2.0 * self.damping * w, 1.0)
    }
}

#[derive(Clone, Copy)]
struct SpringValue {
    state: SpringState,
    target: f32,
    at: Instant,
}

/// The spring's value toward `target` this frame, keyed by `id`. The first value is the target; a new target keeps
/// the current position and velocity. Asks for frames until at rest; Reduce Motion draws the target.
pub fn spring<T: SpringTarget>(
    id: impl Into<ElementId>,
    target: T,
    policy: Spring,
    window: &mut Window,
    cx: &mut App,
) -> T::Output {
    let now = cx.background_executor().now();
    let to = target.target();
    let rest = SpringValue {
        state: SpringState {
            position: to,
            velocity: 0.0,
        },
        target: to,
        at: now,
    };
    let state = window.use_keyed_state(id.into(), cx, |_, _| rest);
    let last = *state.read(cx);
    if last.state.position == to && last.state.velocity == 0.0 {
        return target.resolve(to);
    }
    if cx.reduce_motion() || !policy.travel || policy.response.is_zero() {
        state.update(cx, |s, _| *s = rest);
        return target.resolve(to);
    }
    // The frame that just passed ran toward the old target; the new one takes over from here.
    let elapsed = now.saturating_duration_since(last.at).as_secs_f32();
    let config = policy.config();
    let stepped = config.step(last.state, last.target, elapsed);
    if config.is_settled(stepped, to, policy.epsilon) {
        state.update(cx, |s, _| *s = rest);
        return target.resolve(to);
    }
    state.update(cx, |s, _| {
        *s = SpringValue {
            state: stepped,
            target: to,
            at: now,
        }
    });
    window.request_animation_frame();
    target.resolve(stepped.position)
}

/// A timed move to a new value on an easing curve.
#[derive(Clone, Copy)]
pub struct Transition {
    duration: Duration,
    ease: fn(f32) -> f32,
}

impl Transition {
    /// Eases out on `motion::ease_out_quad`, the app's fade curve, unless [`Self::ease`] says otherwise.
    pub fn new(duration: Duration) -> Self {
        Self {
            duration,
            ease: super::motion::ease_out_quad,
        }
    }

    pub fn ease(mut self, ease: fn(f32) -> f32) -> Self {
        self.ease = ease;
        self
    }
}

#[derive(Clone, Copy)]
struct Fade {
    from: f32,
    reverses_to: f32,
    target: f32,
    at: Instant,
    factor: f32,
    duration: Duration,
    ease: fn(f32) -> f32,
}

impl Fade {
    fn rest(target: f32, policy: Transition, at: Instant) -> Self {
        Self {
            from: target,
            reverses_to: target,
            target,
            at,
            factor: 1.0,
            duration: policy.duration,
            ease: policy.ease,
        }
    }

    /// Eased progress at `now`, and whether the move is still running.
    fn progress(&self, now: Instant) -> (f32, bool) {
        let elapsed = now.saturating_duration_since(self.at);
        if self.duration.is_zero() || elapsed >= self.duration {
            return ((self.ease)(1.0), false);
        }
        let t = elapsed.as_secs_f32() / self.duration.as_secs_f32();
        ((self.ease)(t.clamp(0.0, 1.0)), true)
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The value moving toward `target` this frame, keyed by `id`, as a CSS transition moves: a new target starts from
/// the value now; sent back to where a running move began, it returns in the share of the eased way it had covered.
pub fn transition(
    id: impl Into<ElementId>,
    target: f32,
    policy: Transition,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let now = cx.background_executor().now();
    let state = window.use_keyed_state(id.into(), cx, |_, _| Fade::rest(target, policy, now));
    let last = *state.read(cx);
    if cx.reduce_motion() || policy.duration.is_zero() {
        if last.from != target || last.target != target {
            state.update(cx, |s, _| *s = Fade::rest(target, policy, now));
        }
        return target;
    }
    let (eased, running) = last.progress(now);
    let value = lerp(last.from, last.target, eased);
    if last.target == target {
        if running && last.from != last.target {
            window.request_animation_frame();
        }
        return value;
    }
    let reversing = running && target == last.reverses_to;
    let factor = if reversing {
        (eased * last.factor + (1.0 - last.factor))
            .abs()
            .clamp(0.0, 1.0)
    } else {
        1.0
    };
    let next = Fade {
        from: value,
        reverses_to: if reversing { last.target } else { value },
        target,
        at: now,
        factor,
        duration: policy.duration.mul_f64(f64::from(factor)),
        ease: policy.ease,
    };
    state.update(cx, |s, _| *s = next);
    let (eased, running) = next.progress(now);
    if running {
        window.request_animation_frame();
    }
    lerp(value, target, eased)
}

/// The CSS `cubic-bezier(x1, y1, x2, y2)` curve at progress `t`: solves x(s) = t by bisection, then reads y(s).
pub(super) fn cubic_bezier([x1, y1, x2, y2]: [f32; 4], t: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let curve = |p1: f32, p2: f32, s: f32| {
        let r = 1.0 - s;
        3.0 * r * r * s * p1 + 3.0 * r * s * s * p2 + s * s * s
    };
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..40 {
        let mid = (lo + hi) / 2.0;
        if curve(x1, x2, mid) < t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    curve(y1, y2, (lo + hi) / 2.0)
}
