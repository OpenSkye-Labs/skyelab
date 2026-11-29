//! When the [`super::Scrollbar`] shows, how it fades and slides, and how its thumb widens.

use gpui::{App, Global, Pixels, px};
use std::time::{Duration, Instant};

/// When scrollbars show, from the system's "Show scroll bars" setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollbarMode {
    /// While scrolling, then they fade out.
    Scrolling,
    /// While the pointer is on them.
    Hover,
    Always,
}

impl ScrollbarMode {
    fn is_hover(self) -> bool {
        self == Self::Hover
    }

    pub(super) fn is_always(self) -> bool {
        self == Self::Always
    }

    /// macOS auto-hides only while scrolling; Windows reveals auto-hidden bars on hover and otherwise always shows.
    fn system(auto_hide: bool) -> Self {
        match (auto_hide, cfg!(target_os = "windows")) {
            (true, true) => Self::Hover,
            (true, false) => Self::Scrolling,
            (false, true) => Self::Always,
            (false, false) => Self::Hover,
        }
    }
}

struct Mode(ScrollbarMode);

impl Global for Mode {}

/// Reads the system setting once, at start, as the bars it replaces did.
pub(super) fn init(cx: &mut App) {
    let mode = ScrollbarMode::system(cx.should_auto_hide_scrollbars());
    set_scrollbar_mode(mode, cx);
}

pub fn set_scrollbar_mode(mode: ScrollbarMode, cx: &mut App) {
    cx.set_global(Mode(mode));
    cx.refresh_windows();
}

pub(super) fn mode(cx: &App) -> ScrollbarMode {
    cx.try_global::<Mode>().map_or_else(
        || ScrollbarMode::system(cx.should_auto_hide_scrollbars()),
        |m| m.0,
    )
}

/// How long the bar stays after the last scroll, drag or hover.
pub(super) const IDLE: Duration = Duration::from_secs(2);
const ENTER: Duration = Duration::from_millis(300);
const EXIT: Duration = Duration::from_millis(500);
const EXPAND: Duration = Duration::from_millis(300);

type Curve = fn(f32) -> f32;

fn ease_in_cubic(t: f32) -> f32 {
    t * t * t
}

fn ease_out_cubic(t: f32) -> f32 {
    1. - (1. - t).powi(3)
}

/// The fade and width durations: none in Always mode (the width still moves) or under Reduce Motion.
pub(super) fn durations(mode: ScrollbarMode, reduce: bool) -> (Duration, Duration, Duration) {
    let (enter, exit) = if mode.is_always() || reduce {
        (Duration::ZERO, Duration::ZERO)
    } else {
        (ENTER, EXIT)
    };
    (enter, exit, if reduce { Duration::ZERO } else { EXPAND })
}

#[derive(Debug, Clone, Copy)]
struct Ramp<T> {
    from: T,
    target: T,
    started_at: Instant,
    duration: Duration,
}

impl<T: Copy + PartialEq> Ramp<T> {
    fn settled(value: T, now: Instant) -> Self {
        Self {
            from: value,
            target: value,
            started_at: now,
            duration: Duration::ZERO,
        }
    }

    /// The value at `now` and whether the ramp still runs; `shape` maps the linear progress to the value.
    fn sample(&self, now: Instant, shape: impl FnOnce(T, T, f32) -> T) -> (T, bool) {
        if self.from == self.target || self.duration.is_zero() {
            return (self.target, false);
        }
        let linear = now.saturating_duration_since(self.started_at).as_secs_f32()
            / self.duration.as_secs_f32();
        if linear >= 1. {
            (self.target, false)
        } else {
            (shape(self.from, self.target, linear.clamp(0., 1.)), true)
        }
    }

    fn start(&mut self, from: T, target: T, duration: Duration, now: Instant) {
        *self = Self {
            from,
            target,
            started_at: now,
            duration,
        };
    }
}

/// The thumb's width, eased toward its hovered or resting width; the first frame adopts it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Width {
    ramp: Ramp<Pixels>,
    initialized: bool,
}

impl Width {
    pub fn new(now: Instant) -> Self {
        Self {
            ramp: Ramp::settled(px(0.), now),
            initialized: false,
        }
    }

    fn sample(&self, now: Instant) -> (Pixels, bool) {
        self.ramp
            .sample(now, |a, b, t| a + (b - a) * ease_out_cubic(t))
    }

    pub fn set_target(
        &mut self,
        target: Pixels,
        duration: Duration,
        now: Instant,
    ) -> (Pixels, bool) {
        if duration.is_zero() || !self.initialized {
            self.ramp.start(target, target, Duration::ZERO, now);
            self.initialized = true;
        } else if self.ramp.target != target {
            let from = self.sample(now).0;
            self.ramp.start(from, target, duration, now);
        }
        self.sample(now)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Entrance {
    Fade,
    /// Slide in from the edge while fading: Hover mode, when the thumb itself is pointed at.
    SlideAndFade,
}

impl Entrance {
    pub fn of(mode: ScrollbarMode, thumb_hovered: bool) -> Self {
        if mode.is_hover() && thumb_hovered {
            Self::SlideAndFade
        } else {
            Self::Fade
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Shown {
    pub opacity: f32,
    /// 1 in place, 0 a whole track width out past the edge.
    pub position: f32,
    pub running: bool,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Visibility {
    opacity: Ramp<f32>,
    position: Ramp<f32>,
    entrance: Entrance,
}

impl Visibility {
    pub fn hidden(now: Instant) -> Self {
        Self {
            opacity: Ramp::settled(0., now),
            position: Ramp::settled(0., now),
            entrance: Entrance::Fade,
        }
    }

    /// Fading in is linear and sliding in eases out; leaving eases in on both.
    pub fn sample(&self, now: Instant) -> Shown {
        let entering =
            self.opacity.target > self.opacity.from || self.position.target > self.position.from;
        let (fade, slide): (Curve, Curve) = if entering {
            (|t| t, ease_out_cubic)
        } else {
            (ease_in_cubic, ease_in_cubic)
        };
        let (opacity, a) = self.opacity.sample(now, |f, t, x| f + (t - f) * fade(x));
        let (position, b) = self.position.sample(now, |f, t, x| f + (t - f) * slide(x));
        Shown {
            opacity,
            position,
            running: a || b,
        }
    }

    /// Starts or reverses toward `visible`, over `enter` or `exit` scaled by the distance left, so an interrupted
    /// fade keeps its speed.
    pub fn set_visible(
        &mut self,
        visible: bool,
        entrance: Entrance,
        (enter, exit): (Duration, Duration),
        now: Instant,
    ) {
        let target = if visible { 1. } else { 0. };
        let full = if visible { enter } else { exit };
        if full.is_zero() {
            self.opacity.start(target, target, Duration::ZERO, now);
            self.position.start(target, target, Duration::ZERO, now);
            self.entrance = entrance;
            return;
        }
        if self.opacity.target == target
            && self.position.target == target
            && self.entrance == entrance
        {
            return;
        }
        let at = self.sample(now);
        let from_position = if visible && entrance == Entrance::Fade {
            1.
        } else {
            at.position
        };
        let distance = (target - at.opacity)
            .abs()
            .max((target - from_position).abs());
        let duration = full.mul_f32(distance);
        self.opacity.start(at.opacity, target, duration, now);
        self.position.start(from_position, target, duration, now);
        self.entrance = entrance;
    }
}

/// Whether the bar wants to show: always, while dragged or (Hover mode) hovered, and within `IDLE` of the last
/// scroll or hover. In Scrolling mode a hovered bar stays only if it already shows.
pub(super) fn wants_visible(
    mode: ScrollbarMode,
    hovered: bool,
    dragging: bool,
    last_activity: Option<Instant>,
    showing: bool,
    now: Instant,
) -> bool {
    let keeps = hovered && (mode.is_hover() || (mode == ScrollbarMode::Scrolling && showing));
    keeps
        || mode.is_always()
        || dragging
        || (mode.is_hover() && hovered)
        || last_activity.is_some_and(|at| now.saturating_duration_since(at) < IDLE)
}

/// Whether the pointer's place on the bar is tracked: in Hover mode always, otherwise only while it shows.
pub(super) fn tracks_hover(mode: ScrollbarMode, visible: bool) -> bool {
    mode.is_hover() || visible
}
