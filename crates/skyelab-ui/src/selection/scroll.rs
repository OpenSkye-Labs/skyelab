//! Drag auto-scroll, as gpui-base does it (0.11 `auto_scroll.rs`, `text_selection.rs` 2662-2775): while a drag holds
//! the pointer near or past an edge that cuts selectable text off, the container under it is wheeled every 16 ms,
//! faster the farther past the edge, and the selection follows the pointer.

use super::state::State;
use gpui::{
    App, Bounds, Entity, InputEvent as _, Pixels, Point, ScrollDelta, ScrollEvent, Task, Window,
    point, px,
};
use std::time::Duration;

/// A drag's scrolling: the tick, where it wheels, how fast, and how many ticks moved nothing.
#[derive(Default)]
pub(crate) struct Scroll {
    task: Option<Task<()>>,
    at: Option<Point<Pixels>>,
    delta: Option<Pixels>,
    stall: (Option<Bounds<Pixels>>, u8),
    /// The viewport found while the anchor's text was drawn: it keeps scrolling after that text scrolls away.
    viewport: Option<Bounds<Pixels>>,
}

impl Scroll {
    pub(super) fn stop(&mut self) {
        *self = Self::default();
    }
}

/// gpui-base's speed: none in the middle, from 12 px a tick 16 px inside an edge up to 64 px 80 px past it.
fn delta(y: Pixels, bounds: Bounds<Pixels>) -> Option<Pixels> {
    const MIN: f32 = 12.;
    const MAX: f32 = 64.;
    const INNER: f32 = 16.;
    const RAMP: f32 = 80.;
    let (bottom, top) = (bounds.bottom() - px(INNER), bounds.top() + px(INNER));
    let speed = |past: Pixels| MIN + (past / px(INNER + RAMP)).min(1.) * (MAX - MIN);
    if y > bottom {
        Some(px(speed(y - bottom)))
    } else if y < top {
        Some(px(-speed(top - y)))
    } else {
        None
    }
}

/// Called on each move of a drag: starts, steers or stops the scrolling.
pub(super) fn follow(state: &Entity<State>, at: Point<Pixels>, window: &mut Window, cx: &mut App) {
    const INSET: Pixels = px(1.);
    let viewport = {
        let s = state.read(cx);
        s.scroll_viewport().or(s.scroll.viewport)
    }
    .filter(|b| b.size.width >= INSET * 2. && b.size.height >= INSET * 2.);
    let (speed, at) = match viewport {
        Some(b) => (
            delta(at.y, b),
            point(
                at.x.clamp(b.left() + INSET, b.right() - INSET),
                at.y.clamp(b.top() + INSET, b.bottom() - INSET),
            ),
        ),
        None => (None, at),
    };
    let start = state.update(cx, |s, _| {
        s.scroll.at = Some(at);
        s.scroll.viewport = viewport;
        s.scroll.delta = speed;
        s.scroll.stall = (None, 0);
        if speed.is_none() {
            s.scroll.task = None;
        }
        speed.is_some() && s.scroll.task.is_none()
    });
    if !start {
        return;
    }
    let weak = state.downgrade();
    let task = window.spawn(cx, async move |cx| {
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(16))
                .await;
            let Some(state) = weak.upgrade() else { return };
            let go = cx
                .update(|window, cx| tick(&state, window, cx))
                .unwrap_or(false);
            if !go {
                return;
            }
        }
    });
    state.update(cx, |s, _| s.scroll.task = Some(task));
}

/// One tick: wheel the container under the pointer, then select up to it. `false` ends the loop.
fn tick(state: &Entity<State>, window: &mut Window, cx: &mut App) -> bool {
    let s = state.read(cx);
    let (Some(delta), Some(at)) = (s.scroll.delta, s.scroll.at) else {
        return false;
    };
    if !s.selecting {
        return false;
    }
    // Held off once the container showed over three ticks that it has nowhere left to go.
    let geometry = s.anchor_bounds();
    let stalled = state.update(cx, |s, _| {
        let (last, count) = &mut s.scroll.stall;
        if *last == geometry {
            *count = count.saturating_add(1);
        } else {
            (*last, *count) = (geometry, 0);
        }
        *count >= 3
    });
    if stalled {
        return true;
    }
    let wheel = ScrollEvent {
        position: at,
        delta: ScrollDelta::Pixels(point(px(0.), -delta)),
        ..Default::default()
    };
    window.dispatch_event(wheel.to_platform_input(), cx);
    state.update(cx, |s, _| s.extend_to(at));
    window.refresh();
    true
}
