//! Scrolls a control into view when an accessibility client asks (`AXScrollToVisible`, AccessKit's `ScrollIntoView`).
//! GPUI 0.3.14 drops that request, so `agent-desktop click` refused anything scrolled out of view. Each scroll
//! container records the part of it on screen ([`A11yScrollArea::a11y_scroll_area`]) and each primitive records where
//! it was drawn; on the request the control sends one wheel event into its container, sized to bring it in, the way a
//! user would. Vertical only: a horizontal-only fix would be read as a vertical scroll by a `overflow_y_scroll` box.

use gpui::{
    App, Bounds, Canvas, ListState, Modifiers, ParentElement, Pixels, PlatformInput, Point,
    ScrollDelta, ScrollEvent, ScrollSource, StatefulInteractiveElement, Styled, TouchPhase,
    WeakFocusHandle, Window, WindowId, accesskit, canvas, point, px,
};
use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};

pub type Area = Rc<Cell<Option<Bounds<Pixels>>>>;
type WeakArea = Weak<Cell<Option<Bounds<Pixels>>>>;
/// How an area scrolls its content by `dy` (positive: content moves down), when it has an API for it. Without one,
/// the area gets a wheel event.
type Scroll = Rc<dyn Fn(Pixels, &mut Window, &mut App)>;
type WeakScroll = Weak<dyn Fn(Pixels, &mut Window, &mut App)>;

thread_local! {
    /// Every live scroll area, by window, in draw order. An area's own a11y listeners keep it alive for the frame, so
    /// the weak entries of frames already replaced stop upgrading. (Without an accessibility client the listeners
    /// are dropped at the end of the frame, so only this frame's areas upgrade, and only while it draws.)
    static AREAS: RefCell<Vec<(WindowId, WeakArea, Option<WeakScroll>)>> =
        const { RefCell::new(Vec::new()) };
    /// Each window's focus as its root saw it at the start of the frame ([`note_frame_focus`]).
    static FOCUS: RefCell<Vec<(WindowId, FrameFocus)>> = const { RefCell::new(Vec::new()) };
}

/// Room left between the control and the clip's edge after scrolling.
const MARGIN: Pixels = px(8.);

/// Where a control was last drawn and the clip it was drawn in (its own included, so only its visible part).
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub bounds: Bounds<Pixels>,
    pub clip: Bounds<Pixels>,
}

/// A scroll container whose controls can be scrolled into view. Put it right after `.overflow_*_scroll()` (the audit
/// asks for it).
pub trait A11yScrollArea: StatefulInteractiveElement + ParentElement + Sized {
    fn a11y_scroll_area(self) -> Self {
        area_with(self, None, Pixels::ZERO, Pixels::ZERO)
    }

    /// The area around a GPUI `list`: scrolled through `list`'s own API, never a wheel event (a list that follows its
    /// end reads a wheel as the user scrolling away, #154). `top` and `bottom` leave out what floats over its edges
    /// (the timeline's fade and its composer), so a control under them counts as hidden.
    fn a11y_list_area(self, list: &ListState, top: Pixels, bottom: Pixels) -> Self {
        let list = list.clone();
        let scroll: Scroll = Rc::new(move |dy, window, _| {
            list.scroll_by(-dy);
            // A reveal is the user's own move, like a scroll there: the list stops following its end.
            list.scroll_to(list.logical_scroll_top());
            window.refresh();
        });
        area_with(self, Some(scroll), top, bottom)
    }
}

impl<E: StatefulInteractiveElement + ParentElement> A11yScrollArea for E {}

fn area_with<E: StatefulInteractiveElement + ParentElement>(
    el: E,
    scroll: Option<Scroll>,
    top: Pixels,
    bottom: Pixels,
) -> E {
    let area: Area = Rc::default();
    let register = area.clone();
    let weak_scroll = scroll.as_ref().map(Rc::downgrade);
    // A page down / up from where it is on screen. These listeners also keep `area` and `scroll` alive for the frame.
    let page = |area: Area, scroll: Option<Scroll>, sign: f32| {
        move |_: Option<&accesskit::ActionData>, window: &mut Window, cx: &mut App| {
            if let Some(shown) = area.get() {
                let dy = shown.size.height * (0.8 * sign);
                apply(shown.center(), dy, scroll.as_ref(), window, cx);
            }
        }
    };
    el.on_a11y_action(
        accesskit::Action::ScrollDown,
        page(area.clone(), scroll.clone(), -1.),
    )
    .on_a11y_action(accesskit::Action::ScrollUp, page(area.clone(), scroll, 1.))
    .child(recorder(area, (top, bottom), move |window| {
        let id = window.window_handle().window_id();
        AREAS.with_borrow_mut(|areas| {
            // Pruned only when it has doubled since the last prune, so a frame stays linear.
            if areas.len() == areas.capacity() {
                areas.retain(|(_, w, _)| w.strong_count() > 0);
                areas.reserve(areas.len().max(16));
            }
            areas.push((id, Rc::downgrade(&register), weak_scroll));
        });
    }))
}

/// The child that records a scroll container's visible rect into `area`. Absolute with no insets and no size, it sits
/// at the start of the content box, so it adds no scroll range; inside the container, the content mask is the part of
/// the container on screen whatever the scroll offset.
#[cfg(test)]
pub fn area_recorder(area: Area, then: impl FnOnce(&mut Window) + 'static) -> Canvas<()> {
    recorder(area, (Pixels::ZERO, Pixels::ZERO), then)
}

fn recorder(
    area: Area,
    (top, bottom): (Pixels, Pixels),
    then: impl FnOnce(&mut Window) + 'static,
) -> Canvas<()> {
    canvas(
        move |_, window, _| {
            let mask = window.content_mask().bounds;
            let shown = Bounds::from_corners(
                point(mask.left(), mask.top() + top),
                point(mask.right(), (mask.bottom() - bottom).max(mask.top() + top)),
            );
            area.set(has_room(shown).then_some(shown));
            then(window);
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_0()
}

/// Adds the recorder and the `ScrollIntoView` handler to a control.
pub fn scrolls_into_view<E: StatefulInteractiveElement + ParentElement>(el: E) -> E {
    let seen: Rc<Cell<Option<Seen>>> = Rc::default();
    let record = seen.clone();
    el.child(
        canvas(
            move |bounds, window, _| {
                let clip = window.content_mask().bounds;
                record.set(Some(Seen { bounds, clip }));
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full(),
    )
    .on_a11y_action(accesskit::Action::ScrollIntoView, move |_, window, cx| {
        let Some(target) = seen.get() else {
            return;
        };
        let id = window.window_handle().window_id();
        if let Some((area, scroll)) = area_holding(target, &live_areas(id))
            && let Some((at, dy)) = delta_toward(target.bounds, area)
        {
            apply(at, dy, scroll.as_ref(), window, cx);
        }
    })
}

/// Called by the window's root at the start of each frame: notes whether the focus changed since the last frame.
pub fn note_frame_focus(window: &Window, cx: &App) {
    let now = window.focused(cx);
    with_focus(window.window_handle().window_id(), |f| {
        f.changed = match (&f.last, &now) {
            (Some(last), Some(now)) => last != now,
            (None, None) => false,
            _ => true,
        };
        f.last = now.map(|h| h.downgrade());
        f.requested = false;
    });
}

/// A kit control just drawn at `bounds` that has the focus (`focus_scroll`). On the frame a keyboard move gave it the
/// focus, it is scrolled into view, the way a browser shows a focused element: a `list` around it through GPUI's
/// autoscroll (which places even an off-screen focused row from its real index), other areas through their scroll
/// API or one wheel event after the frame. Mouse focus never scrolls.
pub fn reveal_focused(bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    if !window.last_input_was_keyboard() {
        return;
    }
    let id = window.window_handle().window_id();
    let target = Seen {
        bounds,
        clip: window.content_mask().bounds,
    };
    // The areas are copied now: they live only while this frame draws.
    let area = area_holding(target, &live_areas(id));
    // A list that autoscrolls drops this prepaint and runs a second one: the second one's bounds win.
    let first = with_focus(id, |f| {
        if !f.changed {
            return None;
        }
        let first = !std::mem::replace(&mut f.requested, true);
        let from = match (&f.pending, first) {
            (Some(p), false) => p.from,
            _ => bounds,
        };
        f.pending = Some(Pending {
            from,
            target,
            area: area.clone(),
        });
        Some(first)
    });
    if first == Some(true) {
        window.request_autoscroll(bounds);
        let handle = window.window_handle();
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| settle(window, cx));
        });
    }
}

/// After the reveal's frame: what the list's autoscroll didn't bring into view, the area scrolls.
fn settle(window: &mut Window, cx: &mut App) {
    let id = window.window_handle().window_id();
    let Some(Pending { from, target, area }) = with_focus(id, |f| f.pending.take()) else {
        return;
    };
    let Some((shown, scroll)) = area else {
        return;
    };
    match delta_toward(target.bounds, shown) {
        Some((at, dy)) => apply(at, dy, scroll.as_ref(), window, cx),
        // The list's own autoscroll moved it: settle the list there, as a scroll would.
        None if (from.top() - target.bounds.top()).abs() > px(0.5) => {
            if let Some(scroll) = scroll {
                scroll(Pixels::ZERO, window, cx);
            }
        }
        None => {}
    }
}

#[derive(Default)]
struct FrameFocus {
    last: Option<WeakFocusHandle>,
    changed: bool,
    requested: bool,
    pending: Option<Pending>,
}

struct Pending {
    /// Where the control was before any autoscroll this frame.
    from: Bounds<Pixels>,
    target: Seen,
    area: Option<(Bounds<Pixels>, Option<Scroll>)>,
}

// shortcut: one small entry per window ever opened stays for the process, fine for a handful of windows; prune on
// window close if windows ever come and go by the hundreds.
fn with_focus<R>(id: WindowId, f: impl FnOnce(&mut FrameFocus) -> R) -> R {
    FOCUS.with_borrow_mut(|all| {
        let ix = match all.iter().position(|(w, _)| *w == id) {
            Some(ix) => ix,
            None => {
                all.push((id, FrameFocus::default()));
                all.len() - 1
            }
        };
        f(&mut all[ix].1)
    })
}

fn live_areas(id: WindowId) -> Vec<(Bounds<Pixels>, Option<Scroll>)> {
    AREAS.with_borrow(|areas| {
        areas
            .iter()
            .filter(|(w, _, _)| *w == id)
            .filter_map(|(_, a, s)| Some((a.upgrade()?.get()?, s.as_ref().and_then(Weak::upgrade))))
            .collect()
    })
}

fn area_holding(
    target: Seen,
    areas: &[(Bounds<Pixels>, Option<Scroll>)],
) -> Option<(Bounds<Pixels>, Option<Scroll>)> {
    let rects: Vec<_> = areas.iter().map(|(b, _)| *b).collect();
    area_ix(target, &rects).map(|ix| areas[ix].clone())
}

/// Scrolls an area by `dy`: through its own API when it has one, else with a wheel event at `at`.
fn apply(
    at: Point<Pixels>,
    dy: Pixels,
    scroll: Option<&Scroll>,
    window: &mut Window,
    cx: &mut App,
) {
    match scroll {
        Some(scroll) => scroll(dy, window, cx),
        None => {
            window.dispatch_event(PlatformInput::Scroll(wheel(at, dy)), cx);
        }
    }
}

/// The wheel event that brings `target` into the scroll area holding it, if it isn't in view already.
#[cfg(test)]
pub fn scroll_for(target: Seen, areas: &[Bounds<Pixels>]) -> Option<ScrollEvent> {
    let clip = area_for(target, areas)?;
    wheel_toward(target.bounds, clip)
}

/// The scroll area holding a control: the frontmost (last drawn) one spanning the control's clip horizontally. The
/// clip is every ancestor's clip intersected, so it lies within the area's columns even when the control is scrolled
/// fully away (only its height goes to zero); a narrower box over the same column (a popover) can't hold it. Among
/// those, one that also holds the clip's rows wins, so an earlier scroll box in the same column (a code block's) is
/// passed over for the one around the control.
#[cfg(test)]
pub fn area_for(target: Seen, areas: &[Bounds<Pixels>]) -> Option<Bounds<Pixels>> {
    area_ix(target, areas).map(|ix| areas[ix])
}

fn area_ix(target: Seen, areas: &[Bounds<Pixels>]) -> Option<usize> {
    let (lo, hi) = (target.clip.left(), target.clip.right());
    let slack = px(0.5);
    let columns = |a: &Bounds<Pixels>| a.left() <= lo + slack && hi <= a.right() + slack;
    let rows = |a: &Bounds<Pixels>| {
        a.top() <= target.clip.top() + slack && target.clip.bottom() <= a.bottom() + slack
    };
    areas
        .iter()
        .rposition(|a| columns(a) && rows(a))
        .or_else(|| areas.iter().rposition(columns))
}

/// The vertical wheel event that brings `bounds` inside `clip`, or `None` when it already is.
#[cfg(test)]
pub fn wheel_toward(bounds: Bounds<Pixels>, clip: Bounds<Pixels>) -> Option<ScrollEvent> {
    delta_toward(bounds, clip).map(|(at, dy)| wheel(at, dy))
}

/// Where to scroll (a point inside `clip`, so a wheel there lands on the scroll container) and by how much (positive:
/// content moves down) to bring `bounds` inside `clip`; `None` when it already is.
fn delta_toward(bounds: Bounds<Pixels>, clip: Bounds<Pixels>) -> Option<(Point<Pixels>, Pixels)> {
    if !has_room(clip) {
        return None;
    }
    let dy = shift(bounds.top(), bounds.bottom(), clip.top(), clip.bottom());
    if dy == Pixels::ZERO {
        return None;
    }
    let position = point(
        bounds
            .center()
            .x
            .clamp(clip.left() + px(1.), clip.right() - px(1.)),
        bounds
            .center()
            .y
            .clamp(clip.top() + px(1.), clip.bottom() - px(1.)),
    );
    Some((position, dy))
}

fn wheel(position: gpui::Point<Pixels>, dy: Pixels) -> ScrollEvent {
    ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(Pixels::ZERO, dy)),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
        source: ScrollSource::Pointer,
    }
}

/// How far content must move (positive: down) so `lo..hi` sits inside `clip_lo..clip_hi`. A control taller than the
/// clip lines up its top.
fn shift(lo: Pixels, hi: Pixels, clip_lo: Pixels, clip_hi: Pixels) -> Pixels {
    if lo < clip_lo {
        clip_lo - lo + MARGIN
    } else if hi > clip_hi {
        (clip_hi - hi - MARGIN).max(clip_lo - lo)
    } else {
        Pixels::ZERO
    }
}

fn has_room(clip: Bounds<Pixels>) -> bool {
    clip.size.width > px(2.) && clip.size.height > px(2.)
}

#[cfg(test)]
#[path = "a11y_scroll_test.rs"]
mod tests;
