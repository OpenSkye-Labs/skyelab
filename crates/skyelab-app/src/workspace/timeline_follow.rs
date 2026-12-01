//! The timeline's glide: while a turn runs, the list moves to its end on the app's spring instead of GPUI's
//! tail follow snapping there on every layout; a reveal (an expanded row) glides to a set top the same way. The step
//! is plain arithmetic over the list's tops in pixels, so it is tested without a window.

use std::time::{Duration, Instant};

/// Where a glide goes: the list's end (it follows it as it grows), or a fixed top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::workspace) enum Target {
    End,
    Top(f32),
}

/// One list's glide, kept between frames.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::workspace) struct Glide {
    target: Option<Target>,
    /// Where the glide left the list's top last frame, and how far above its end that was. Above both means the user
    /// scrolled up; rows above changing height, or getting shorter at the end, move the top but not away from the end.
    left_at: Option<(f32, f32)>,
    velocity: f32,
    at: Option<Instant>,
}

/// The list this frame, before it lays out.
#[derive(Clone, Copy, Debug)]
pub(in crate::workspace) struct Frame {
    /// The list's top in pixels.
    pub top: f32,
    /// The top at which the list rests at its end.
    pub rest: f32,
    pub viewport: f32,
    pub now: Instant,
    pub reduce_motion: bool,
    /// A turn runs: a glide that reaches the end stays on it, ready for the next line.
    pub keep_following: bool,
    /// Something moved the list since the last step (a wheel, a jump, a clamp to a shorter end), rather than only rows
    /// above changing height.
    pub moved: bool,
}

/// What the list does this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::workspace) enum Step {
    /// Nothing to do: no glide, or the user took over.
    Idle,
    /// Scroll by this many pixels and draw another frame.
    Move(f32),
    /// Scroll by this many pixels and stop there: the glide arrived (or Reduce Motion jumps there). A glide to the end
    /// stays on it while `keep_following` and motion is on; otherwise it ended, and the list follows its end the plain
    /// way.
    Rest(f32),
}

/// The first frame's step, with no earlier frame to measure from.
const FRAME: Duration = Duration::from_millis(16);
const MAX_STEP: Duration = Duration::from_millis(50);
const ARRIVE: f32 = crate::ui::motion::SPRING_PX.epsilon();

impl Glide {
    /// Glides to `target` from wherever the list is; a glide already running keeps its speed.
    pub(in crate::workspace) fn start(&mut self, target: Target) {
        if self.target.is_none() {
            *self = Self::default();
        }
        self.target = Some(target);
    }

    pub(in crate::workspace) fn is_active(&self) -> bool {
        self.target.is_some()
    }

    pub(in crate::workspace) fn stop(&mut self) {
        *self = Self::default();
    }

    /// Arrived at `to`: a glide to the end stays there while a turn runs (and Reduce Motion is off); any other ends.
    fn rest(&mut self, target: Target, to: f32, f: Frame) {
        *self = Self::default();
        if target == Target::End && f.keep_following && !f.reduce_motion {
            self.target = Some(Target::End);
            self.left_at = Some((to, below_end(to, f.rest)));
        }
    }

    /// A glide to the end: the turn's follow, or Scroll to end.
    pub(in crate::workspace) fn follows_end(&self) -> bool {
        self.target == Some(Target::End)
    }

    pub(in crate::workspace) fn step(&mut self, f: Frame) -> Step {
        let Some(target) = self.target else {
            return Step::Idle;
        };
        // Moved, up from where it was left and further from the end: the user scrolled up. A top that only dropped (a
        // tall row above laid out shorter, a clamp to a reply shorter until its parse lands) stopped the follow short
        // of the end (#154).
        if f.moved
            && self.left_at.is_some_and(|(left, below)| {
                f.top < left - ARRIVE && below_end(f.top, f.rest) > below + ARRIVE
            })
        {
            self.stop(); // the user scrolled up
            return Step::Idle;
        }
        let to = match target {
            Target::End => f.rest,
            Target::Top(top) => top.min(f.rest),
        };
        let gap = to - f.top;
        if f.reduce_motion || gap.abs() <= ARRIVE {
            self.rest(target, to, f);
            return Step::Rest(gap);
        }
        // A target over two viewports away jumps to one viewport short of it first: a glide never walks far.
        let from = if gap.abs() > 2. * f.viewport {
            to - f.viewport * gap.signum()
        } else {
            f.top
        };
        let dt = self
            .at
            .map_or(FRAME, |at| f.now.saturating_duration_since(at))
            .clamp(Duration::from_millis(1), MAX_STEP);
        let spring = crate::ui::motion::SPRING_PX;
        let state = spring.config().step(
            gpui::SpringState {
                position: from,
                velocity: self.velocity,
            },
            to,
            dt.as_secs_f32(),
        );
        // Critically damped never overshoots a still target; a target that moved back is met, not passed.
        let next = if gap > 0. {
            state.position.clamp(f.top, to)
        } else {
            state.position.clamp(to, f.top)
        };
        if (to - next).abs() <= ARRIVE {
            self.rest(target, to, f);
            return Step::Rest(gap);
        }
        self.velocity = state.velocity;
        self.left_at = Some((next, below_end(next, f.rest)));
        self.at = Some(f.now);
        Step::Move(next - f.top)
    }
}

/// How far `top` is above the list's end at `rest`: none past it (the end is short while new rows aren't measured).
fn below_end(top: f32, rest: f32) -> f32 {
    (rest - top).max(0.)
}

/// How far to scroll so a row that opened at `row` (top, bottom) shows: its bottom into the viewport (`view`, top
/// and bottom), never so far that its top leaves it (T3's disclosure reveal). 0 when it already shows.
pub(in crate::workspace) fn reveal_delta(row: (f32, f32), view: (f32, f32)) -> f32 {
    (row.1 - view.1).min(row.0 - view.0).max(0.)
}

#[cfg(test)]
#[path = "timeline_follow_tests.rs"]
mod tests;
