//! Test only: gpui-base 0.11.0's scrollbar motion, frozen before stage 8e removed it (src/scrollbar.rs 32-636,
//! 1357-1423, 1507-1544, 1805-1937), with `Instant::now()` turned into a `now` argument so a test clock can drive it,
//! and gpui-component 0.11.0's motion tokens (theme/mod.rs 81-88, 131-143). The bodies are theirs, line for line.

use gpui::{Pixels, px};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RefMode {
    Scrolling,
    Hover,
    Always,
}

impl RefMode {
    fn is_hover(&self) -> bool {
        matches!(self, Self::Hover)
    }
    fn is_always(&self) -> bool {
        matches!(self, Self::Always)
    }
}

const IDLE: Duration = Duration::from_secs(2);
const ENTER: Duration = Duration::from_millis(300);
const EXIT: Duration = Duration::from_millis(500);
const EXPAND: Duration = Duration::from_millis(300);
pub(super) const THUMB_WIDTH: Pixels = px(6.);
pub(super) const THUMB_ACTIVE_WIDTH: Pixels = px(8.);
pub(super) const TRACK: Pixels = px(16.);

fn ease_in_cubic(t: f32) -> f32 {
    t * t * t
}

fn ease_out_cubic(t: f32) -> f32 {
    1. - (1. - t).powi(3)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Entrance {
    Fade,
    SlideAndFade,
}

fn entrance_for(mode: RefMode, thumb_hovered: bool) -> Entrance {
    // gpui-component: Fade, and SlideAndFade for the thumb in Hover mode.
    if mode.is_hover() && thumb_hovered {
        Entrance::SlideAndFade
    } else {
        Entrance::Fade
    }
}

#[derive(Debug, Clone, Copy)]
struct ScalarTransition<T> {
    from: T,
    target: T,
    started_at: Instant,
    duration: Duration,
}

impl<T: Copy + PartialEq> ScalarTransition<T> {
    fn settled(value: T, now: Instant) -> Self {
        Self {
            from: value,
            target: value,
            started_at: now,
            duration: Duration::ZERO,
        }
    }

    fn sample(&self, now: Instant, interpolate: impl FnOnce(T, T, f32) -> T) -> (T, bool) {
        if self.from == self.target || self.duration.is_zero() {
            return (self.target, false);
        }
        let linear = now.saturating_duration_since(self.started_at).as_secs_f32()
            / self.duration.as_secs_f32();
        if linear >= 1.0 {
            (self.target, false)
        } else {
            (
                interpolate(self.from, self.target, linear.clamp(0.0, 1.0)),
                true,
            )
        }
    }

    fn start(&mut self, from: T, target: T, duration: Duration, now: Instant) {
        self.from = from;
        self.target = target;
        self.started_at = now;
        self.duration = duration;
    }

    fn settle(&mut self, target: T, now: Instant) {
        self.start(target, target, Duration::ZERO, now);
    }
}

#[derive(Debug, Clone, Copy)]
struct WidthAnimation {
    transition: ScalarTransition<Pixels>,
    initialized: bool,
}

impl WidthAnimation {
    fn new(now: Instant) -> Self {
        Self {
            transition: ScalarTransition::settled(Pixels::ZERO, now),
            initialized: false,
        }
    }

    fn sample(&self, now: Instant) -> (Pixels, bool) {
        self.transition.sample(now, |from, target, linear| {
            from + (target - from) * ease_out_cubic(linear)
        })
    }

    fn set_target(&mut self, target: Pixels, duration: Duration, now: Instant) -> (Pixels, bool) {
        if duration.is_zero() || !self.initialized {
            self.transition.settle(target, now);
            self.initialized = true;
        } else if self.transition.target != target {
            let from = self.sample(now).0;
            self.transition.start(from, target, duration, now);
        }
        self.sample(now)
    }
}

#[derive(Debug, Clone, Copy)]
struct VisibilityAnimation {
    opacity: ScalarTransition<f32>,
    position: ScalarTransition<f32>,
    entrance: Entrance,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct VisibilitySample {
    pub opacity: f32,
    pub position: f32,
}

impl VisibilityAnimation {
    fn hidden(now: Instant) -> Self {
        Self {
            opacity: ScalarTransition::settled(0.0, now),
            position: ScalarTransition::settled(0.0, now),
            entrance: Entrance::Fade,
        }
    }

    fn sample(&self, now: Instant) -> VisibilitySample {
        let entering =
            self.opacity.target > self.opacity.from || self.position.target > self.position.from;
        let (opacity, _) = self.opacity.sample(now, |from, target, linear| {
            let factor = if entering {
                linear
            } else {
                ease_in_cubic(linear)
            };
            from + (target - from) * factor
        });
        let (position, _) = self.position.sample(now, |from, target, linear| {
            let factor = if entering {
                ease_out_cubic(linear)
            } else {
                ease_in_cubic(linear)
            };
            from + (target - from) * factor
        });
        VisibilitySample {
            opacity,
            position,
        }
    }

    fn set_visible(
        &mut self,
        visible: bool,
        entrance: Entrance,
        enter: Duration,
        exit: Duration,
        now: Instant,
    ) {
        let target = if visible { 1.0 } else { 0.0 };
        let full_duration = if visible { enter } else { exit };
        if full_duration.is_zero() {
            self.opacity.settle(target, now);
            self.position.settle(target, now);
            self.entrance = entrance;
            return;
        }
        if self.opacity.target == target
            && self.position.target == target
            && self.entrance == entrance
        {
            return;
        }
        let sample = self.sample(now);
        let from_position = if visible && entrance == Entrance::Fade {
            1.0
        } else {
            sample.position
        };
        let distance = (target - sample.opacity)
            .abs()
            .max((target - from_position).abs());
        let duration = full_duration.mul_f32(distance);
        self.opacity.start(sample.opacity, target, duration, now);
        self.position.start(from_position, target, duration, now);
        self.entrance = entrance;
    }
}

fn wants_visible(
    mode: RefMode,
    is_hovered: bool,
    is_dragging: bool,
    last_scroll_time: Option<Instant>,
    idle: Duration,
    now: Instant,
) -> bool {
    mode.is_always()
        || is_dragging
        || (mode.is_hover() && is_hovered)
        || last_scroll_time.is_some_and(|last| now.saturating_duration_since(last) < idle)
}

fn tracks_thumb_hover(mode: RefMode, is_visible: bool) -> bool {
    mode.is_hover() || is_visible
}

fn hover_keeps_visible(mode: RefMode, is_hovered: bool, is_currently_visible: bool) -> bool {
    is_hovered && (mode.is_hover() || (mode == RefMode::Scrolling && is_currently_visible))
}

/// What a frame paints: the thumb's opacity factor, its width, and how far right it slid.
#[derive(Debug, Clone, Copy)]
pub(super) struct Painted {
    pub opacity: f32,
    pub width: Pixels,
    pub slide: Pixels,
    /// Whether the paint pass would install the mouse-down handler and track hover (`is_visible`, 1675).
    pub visible: bool,
    /// Painted in the hovered-thumb color (`style_for_hovered_thumb` / `style_for_active`).
    pub hot: bool,
}

/// `ScrollbarStateInner` with one axis (vertical), and the element glue that drives it.
pub(super) struct RefBar {
    mode: RefMode,
    reduce: bool,
    hovered_axis: bool,
    hovered_on_thumb: bool,
    dragged: bool,
    last_scroll_offset: Pixels,
    last_scroll_time: Option<Instant>,
    visibility: VisibilityAnimation,
    width: WidthAnimation,
    last: Option<Painted>,
    /// When the idle timer prepaint scheduled (1405-1422) fires and redraws.
    idle_timer: Option<Instant>,
}

impl RefBar {
    pub fn new(mode: RefMode, reduce: bool, now: Instant) -> Self {
        Self {
            mode,
            reduce,
            hovered_axis: false,
            hovered_on_thumb: false,
            dragged: false,
            last_scroll_offset: px(0.),
            last_scroll_time: None,
            visibility: VisibilityAnimation::hidden(now),
            width: WidthAnimation::new(now),
            last: None,
            idle_timer: None,
        }
    }

    fn is_scrollbar_visible(&self, now: Instant) -> bool {
        self.dragged || self.visibility.sample(now).opacity > 0.0
    }

    /// prepaint, 1357-1423 and 1507-1544.
    pub fn prepaint(&mut self, offset: Pixels, now: Instant) -> Painted {
        let mode = self.mode;
        let (enter, exit) = if !mode.is_always() && !self.reduce {
            (ENTER, EXIT)
        } else {
            (Duration::ZERO, Duration::ZERO)
        };
        let expand = if self.reduce { Duration::ZERO } else { EXPAND };
        if offset != self.last_scroll_offset {
            self.last_scroll_offset = offset;
            self.last_scroll_time = Some(now);
        }
        let is_hovered = self.hovered_axis || self.hovered_on_thumb;
        let is_dragging = self.dragged;
        let is_currently_visible = self.visibility.sample(now).opacity > 0.0;
        let visible = hover_keeps_visible(mode, is_hovered, is_currently_visible)
            || wants_visible(mode, is_hovered, is_dragging, self.last_scroll_time, IDLE, now);
        self.visibility.set_visible(
            visible,
            entrance_for(mode, self.hovered_on_thumb),
            enter,
            exit,
            now,
        );
        let v = self.visibility.sample(now);
        if !is_hovered
            && !is_dragging
            && let Some(last_time) = self.last_scroll_time
        {
            let elapsed = now.saturating_duration_since(last_time);
            if elapsed < IDLE && self.idle_timer.is_none() {
                self.idle_timer = Some(now + (IDLE - elapsed));
            }
        }
        let thumb_width = if self.dragged {
            THUMB_ACTIVE_WIDTH
        } else if (mode.is_hover() || mode == RefMode::Scrolling || mode.is_always())
            && (self.hovered_axis || self.hovered_on_thumb)
        {
            if self.hovered_on_thumb {
                THUMB_ACTIVE_WIDTH
            } else {
                THUMB_WIDTH
            }
        } else {
            THUMB_WIDTH
        };
        let (width, _) = self.width.set_target(thumb_width, expand, now);
        let painted = Painted {
            opacity: v.opacity,
            width,
            slide: TRACK * (1.0 - v.position.clamp(0.0, 1.0)),
            visible: visible || v.opacity > 0.0,
            hot: self.dragged || self.hovered_on_thumb,
        };
        self.last = Some(painted);
        painted
    }

    /// Whether the idle timer fired by `now`: gpui-base redraws then, so a correct bar must draw too.
    pub fn timer_fires(&mut self, now: Instant) -> bool {
        let fired = self.idle_timer.is_some_and(|at| at <= now);
        if fired {
            self.idle_timer = None;
        }
        fired
    }

    /// The paint pass's mouse-move listener, 1851-1881, with the last frame's `is_visible`.
    pub fn mouse_move(&mut self, bar_hovered: bool, on_thumb: bool, now: Instant) {
        let is_visible = self.last.is_some_and(|p| p.visible);
        let need_hover_to_update = self.mode.is_hover() || is_visible;
        if bar_hovered && need_hover_to_update {
            self.hovered_axis = true;
            self.last_scroll_time = Some(now);
        } else if self.hovered_axis {
            self.hovered_axis = false;
            self.last_scroll_time = Some(now);
        }
        if tracks_thumb_hover(self.mode, is_visible) && bar_hovered && on_thumb {
            if !self.hovered_on_thumb {
                let shown = self.is_scrollbar_visible(now);
                self.hovered_on_thumb = true;
                if shown {
                    self.last_scroll_time = Some(now);
                }
            }
        } else if self.hovered_on_thumb {
            self.hovered_on_thumb = false;
        }
    }

    /// A left press on the thumb while the bar is visible (1805-1825).
    pub fn press_thumb(&mut self) {
        if self.last.is_some_and(|p| p.visible) {
            self.dragged = true;
        }
    }

    /// The release that ends a drag (1917-1936, `with_unset_drag_pos`).
    pub fn release(&mut self, now: Instant) {
        if self.dragged {
            self.dragged = false;
            self.last_scroll_time = Some(now);
        }
    }
}
