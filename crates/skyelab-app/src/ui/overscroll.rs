//! The stretch past a scroll area's end and its return, for [`super::ScrollBounce`]: the list keeps its clamped
//! offset, and only the drawing moves. Tuned to an `NSScrollView` measured on macOS, as gpui-base 0.11.0 tuned its own.

use gpui::TouchPhase;
use std::time::{Duration, Instant};

/// How much of the travel past the end the edge follows at first.
const TRACKING: f32 = 0.075;
/// The return's period: 2π / 12.5 per second, critically damped.
const RESPONSE: Duration = Duration::from_micros(502_655);
/// The farthest the edge goes past its end, stretched or thrown.
const MAX_STRETCH: f32 = 36.;
/// A pause without packets ends a gesture: momentum and phaseless devices send no end of their own.
const GESTURE_GAP: Duration = Duration::from_millis(250);
/// The share of the text's speed the edge carries when the text runs into it or a finger lets go of it.
const CARRY: f32 = 0.31;
/// A finger that sends nothing for this long before lifting has stopped.
const STILL: Duration = Duration::from_millis(50);
/// The interval assumed for the first packet of a stream.
const FRAME: f32 = 1. / 60.;
/// How far back the stream's speed is read: a slow frame hands over several packets at once.
const SPEED_SPAN: Duration = Duration::from_millis(50);
/// The most a packet's unused part can be and still be `f32` rounding far from the start.
const ROUNDING: f32 = 0.01;

fn omega() -> f32 {
    std::f32::consts::TAU / RESPONSE.as_secs_f32()
}

/// The largest outward speed, at most `speed`, that keeps an edge at `position` within `max`. The edge follows
/// `(position + speed·t)·e^(−ωt)`, which peaks at `speed/ω · e^(ω·position/speed − 1)`.
fn limit_throw(position: f32, speed: f32, omega: f32, max: f32) -> f32 {
    let peak = |speed: f32| {
        if speed <= omega * position {
            position
        } else {
            speed / omega * (omega * position / speed - 1.).exp()
        }
    };
    if peak(speed) <= max {
        return speed;
    }
    let (mut low, mut high) = (0., speed);
    for _ in 0..24 {
        let mid = (low + high) / 2.;
        if peak(mid) <= max {
            low = mid;
        } else {
            high = mid;
        }
    }
    low
}

#[derive(Default)]
struct Physics {
    position: f32,
    velocity: f32,
    dragging: bool,
    extent: f32,
}

impl Physics {
    fn is_moving(&self) -> bool {
        !self.dragging && (self.position != 0. || self.velocity != 0.)
    }

    fn offset(&self) -> f32 {
        if !self.dragging {
            return self.position;
        }
        let d = self.extent.max(1.);
        let stretch = self.position * TRACKING / (1. + TRACKING * self.position.abs() / d);
        MAX_STRETCH * (stretch / MAX_STRETCH).tanh()
    }

    fn begin(&mut self, extent: f32) {
        let offset = self.offset();
        // A displaced edge keeps the extent it was stretched under, so grabbing it again doesn't jump.
        if offset == 0. || self.extent <= 0. {
            self.extent = extent.max(1.);
        }
        let stretch = MAX_STRETCH * (offset / MAX_STRETCH).clamp(-0.999, 0.999).atanh();
        self.position = stretch / (TRACKING * (1. - stretch.abs() / self.extent).max(0.01));
        self.velocity = 0.;
        self.dragging = true;
    }

    /// Applies finger travel; returns the part that crosses back into the list.
    fn pull(&mut self, delta: f32) -> f32 {
        let previous = self.position;
        let next = previous + delta;
        if previous != 0. && previous.signum() != next.signum() {
            self.position = 0.;
            next
        } else {
            self.position = next;
            0.
        }
    }

    /// Lets go from wherever the edge is, carrying `velocity` outward (never back across the edge).
    fn let_go(&mut self, velocity: f32) {
        self.position = self.offset();
        self.dragging = false;
        let omega = omega();
        let outward = if self.position * velocity >= 0. {
            velocity
        } else {
            0.
        };
        let outward =
            outward.signum() * limit_throw(self.position.abs(), outward.abs(), omega, MAX_STRETCH);
        self.velocity = outward - omega * self.position;
    }

    /// Exact critically damped integration, independent of the frame rate. Whether it still moves.
    fn step(&mut self, seconds: f32) -> bool {
        if self.dragging || (self.position == 0. && self.velocity == 0.) {
            return false;
        }
        let omega = omega();
        let decay = (-omega * seconds).exp();
        let c = self.velocity + omega * self.position;
        self.position = (self.position + c * seconds) * decay;
        self.velocity = (self.velocity - omega * c * seconds) * decay;
        if self.position.abs() < 0.1 && self.velocity.abs() < 1. {
            self.position = 0.;
            self.velocity = 0.;
            false
        } else {
            true
        }
    }
}

#[derive(Default)]
pub(super) struct Overscroll {
    physics: Physics,
    sampled_at: Option<Instant>,
    last_packet_at: Option<Instant>,
    /// When the stream last moved; its speed in px/s.
    moved_at: Option<Instant>,
    velocity: f32,
    /// The packets within the last `SPEED_SPAN`, and the one before them.
    moves: Vec<(Instant, f32)>,
    /// A finger rests on the trackpad and hasn't moved since it touched.
    resting: bool,
    /// The edge already answered this gesture; the momentum after it only scrolls.
    spent: bool,
    /// The trackpad reported a touch or a lift in this stream, so its phaseless packets are momentum (a
    /// smooth-scrolling mouse on macOS sends the same packets, but never a touch or a lift).
    touched: bool,
}

impl Overscroll {
    /// How far the content is drawn from where it scrolled to.
    pub fn offset(&self) -> f32 {
        self.physics.offset()
    }

    fn start_gesture(&mut self) {
        self.spent = false;
        self.touched = false;
        self.velocity = 0.;
        self.moves.clear();
    }

    fn sample(&mut self, dy: f32, now: Instant) {
        if dy == 0. {
            return;
        }
        if self.moves.last().is_some_and(|&(_, last)| last * dy < 0.) {
            self.moves.clear();
        }
        self.moves.push((now, dy));
        let start = self
            .moves
            .iter()
            .rposition(|&(at, _)| now.saturating_duration_since(at) > SPEED_SPAN)
            .unwrap_or(0);
        self.moves.drain(..start);
        let (first, _) = self.moves[0];
        let seconds = now.saturating_duration_since(first).as_secs_f32();
        self.velocity = if seconds > 0. && self.moves.len() > 1 {
            self.moves[1..].iter().map(|&(_, dy)| dy).sum::<f32>() / seconds
        } else {
            self.moves.iter().map(|&(_, dy)| dy).sum::<f32>() / FRAME
        };
        self.moved_at = Some(now);
    }

    /// A packet not handed to [`Self::packet`] (a sideways one) still keeps the stream going and marks a touch.
    pub fn touch_phase(&mut self, phase: TouchPhase, now: Instant) {
        self.follow(now);
        if phase != TouchPhase::Moved {
            self.touched = true;
        }
    }

    /// A pause starts a new gesture, unless a finger holds the edge (it sends nothing while it rests).
    fn follow(&mut self, now: Instant) {
        let gap = self
            .last_packet_at
            .replace(now)
            .map(|at| now.saturating_duration_since(at))
            .filter(|gap| *gap < GESTURE_GAP);
        if gap.is_none() && !self.physics.dragging {
            self.start_gesture();
            self.moved_at = None;
        }
    }

    /// One vertical packet of `dy` over a viewport `extent` tall. `scroll` moves the content by a delta and returns
    /// how much of it was used. Whether the stretch changed.
    pub fn packet(
        &mut self,
        dy: f32,
        phase: TouchPhase,
        extent: f32,
        now: Instant,
        mut scroll: impl FnMut(f32) -> f32,
    ) -> bool {
        let before = self.offset();
        let mut thrown = false;
        self.follow(now);
        self.sample(dy, now);
        if phase != TouchPhase::Moved {
            self.touched = true;
        }
        if phase == TouchPhase::Started {
            self.physics.begin(extent);
            self.spent = false;
            self.resting = dy == 0.;
        } else if dy != 0. {
            self.resting = false;
        } else if self.resting && self.physics.dragging {
            // GPUI reports a touch-and-lift with no move as a move of nothing: let go where it is held.
            self.resting = false;
            self.physics.let_go(0.);
            self.spent = self.offset() != 0.;
            if self.spent {
                self.sampled_at = Some(now);
            }
            return self.physics.is_moving();
        }
        if self.physics.dragging {
            let rest = if self.offset() != 0. {
                self.physics.pull(dy)
            } else {
                dy
            };
            if rest != 0. {
                let unused = rest - scroll(rest);
                if unused.abs() > ROUNDING {
                    self.physics.pull(unused);
                }
            }
            if matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled) {
                let moving = self
                    .moved_at
                    .is_some_and(|at| now.saturating_duration_since(at) < STILL);
                let velocity = if moving && self.offset() != 0. {
                    self.velocity
                } else {
                    0.
                };
                self.physics.let_go(velocity * CARRY);
                thrown = true;
                self.spent = self.offset() != 0.;
            }
        } else if self.spent || cfg!(target_os = "macos") && !self.touched {
            scroll(dy);
        } else {
            let unused = dy - scroll(dy);
            if unused.abs() > ROUNDING {
                self.physics.let_go(self.velocity * CARRY);
                thrown = true;
                self.spent = true;
            }
        }
        let changed = (thrown && self.physics.is_moving()) || self.offset() != before;
        if thrown || (changed && self.sampled_at.is_none()) {
            self.sampled_at = Some(now);
        }
        changed
    }

    /// Advances the return to `now`; whether it still moves.
    pub fn step(&mut self, now: Instant) -> bool {
        let elapsed = self
            .sampled_at
            .replace(now)
            .map_or(0., |at| now.saturating_duration_since(at).as_secs_f32());
        let moving = self.physics.step(elapsed);
        if !moving {
            self.sampled_at = None;
        }
        moving
    }

    /// Drops any stretch at once.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}
