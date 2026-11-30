//! The stream fade of one text leaf (a paragraph, a heading, a code block), as T3 fades a newly inserted markdown
//! block: a leaf that starts fades in as one piece, text the stream adds to it while it fades joins that fade, and text
//! added once it is in shows at once.

use std::ops::Range;
use std::time::{Duration, Instant};

/// How a reply's streamed text fades in; [`super::stream_fade`] builds the app's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Motion {
    pub fade: Duration,
}

/// One leaf's fade: the bytes it covers and when it started.
pub struct Fade {
    motion: Motion,
    running: Option<(Range<usize>, Instant)>,
}

impl Fade {
    pub fn new(motion: Motion) -> Self {
        Self {
            motion,
            running: None,
        }
    }

    /// The leaf's text went from `old` to `new` at `now`. A leaf that was empty starts its fade; text added while the
    /// fade runs joins it (the whole leaf is at the fade's alpha, as T3's block element is); after the fade, it shows at once.
    pub fn record(&mut self, old: &str, new: &str, now: Instant) {
        if self.motion.fade.is_zero() {
            self.running = None;
            return;
        }
        let ended = |started: Instant| now.saturating_duration_since(started) >= self.motion.fade;
        match &mut self.running {
            Some((_, started)) if ended(*started) => self.running = None,
            Some((range, _)) => range.end = new.len(),
            None if old.is_empty() && !new.is_empty() => self.running = Some((0..new.len(), now)),
            None => {}
        }
    }

    /// The fading range and how much of its color it shows (0 = transparent), or `None` once nothing fades.
    pub fn frame(&mut self, now: Instant, reduce_motion: bool) -> Option<Vec<(Range<usize>, f32)>> {
        if reduce_motion || self.motion.fade.is_zero() {
            self.running = None;
        }
        let fade = self.motion.fade.as_secs_f32();
        let (range, started) = self.running.clone()?;
        let t = now.saturating_duration_since(started).as_secs_f32() / fade;
        if t >= 1. || range.is_empty() {
            self.running = None;
            return None;
        }
        Some(vec![(range, ease_out(t).clamp(0., 1.))])
    }
}

/// CSS `ease-out`: cubic-bezier(0, 0, 0.58, 1), solved for `t` by bisection.
fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    let bezier = |u: f32, p1: f32, p2: f32| {
        3. * (1. - u) * (1. - u) * u * p1 + 3. * (1. - u) * u * u * p2 + u * u * u
    };
    let (mut lo, mut hi) = (0f32, 1f32);
    for _ in 0..40 {
        let mid = (lo + hi) / 2.;
        if bezier(mid, 0., 0.58) < t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    bezier((lo + hi) / 2., 0., 1.)
}
