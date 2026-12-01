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
/// What floats over an area's top and bottom edges.
type Inset = (Pixels, Pixels);
type WeakArea = Weak<Cell<Option<Bounds<Pixels>>>>;
/// How an area scrolls its content by `dy` (positive: content moves down), when it has an API for it. Without one,
/// the area gets a wheel event.
type Scroll = Rc<dyn Fn(Pixels, &mut Window, &mut App)>;
type WeakScroll = Weak<dyn Fn(Pixels, &mut Window, &mut App)>;
/// One registered area: its window, where it is on screen (live only while its frame draws), its scroll API and inset.
type AreaEntry = (WindowId, WeakArea, Option<WeakScroll>, Inset);
/// An area as a reveal uses it: the part a reader sees, and its scroll API.
type SeenArea = (Bounds<Pixels>, Option<Scroll>);

thread_local! {
    /// Every live scroll area, by window, in draw order. An area's own a11y listeners keep it alive for the frame, so
    /// the weak entries of frames already replaced stop upgrading. (Without an accessibility client the listeners
    /// are dropped at the end of the frame, so only this frame's areas upgrade, and only while it draws.)
    static AREAS: RefCell<Vec<AreaEntry>> =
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
        area_with(self, None, Shown::Mask, (Pixels::ZERO, Pixels::ZERO))
    }

    /// The area around a GPUI `uniform_list`: its box (it doesn't scroll itself, the list inside does), scrolled by a
    /// wheel event over the list.
    fn a11y_uniform_list_area(self) -> Self {
        area_with(self, None, Shown::Box, (Pixels::ZERO, Pixels::ZERO))
    }

    /// The area around a GPUI `list`: scrolled through `list`'s own API, never a wheel event (a list that follows its
    /// end reads a wheel as the user scrolling away, #154).
    fn a11y_list_area(self, list: &ListState) -> Self {
        self.a11y_list_area_inset(list, Pixels::ZERO, Pixels::ZERO)
    }

    /// [`Self::a11y_list_area`] leaving out what floats over its edges (`top`, `bottom`: the timeline's fade and its
    /// composer), so a control under them counts as hidden.
    fn a11y_list_area_inset(self, list: &ListState, top: Pixels, bottom: Pixels) -> Self {
        let shown = Shown::List(list.clone());
        let list = list.clone();
        let scroll: Scroll = Rc::new(move |dy, window, _| {
            list.scroll_by(-dy);
            // A reveal is the user's own move, like a scroll there: the list stops following its end.
            list.scroll_to(list.logical_scroll_top());
            window.refresh();
        });
        area_with(self, Some(scroll), shown, (top, bottom))
    }
}

impl<E: StatefulInteractiveElement + ParentElement> A11yScrollArea for E {}

/// Which rect an area records as on screen.
enum Shown {
    /// A container that scrolls itself: the clip inside it.
    Mask,
    /// A wrapper around a `uniform_list`: its own box, cut to the clip.
    Box,
    /// A wrapper around a `list`: the list's viewport, which leaves out whatever else the wrapper holds (a find bar
    /// above the rows), cut to the clip.
    List(ListState),
}

fn area_with<E: StatefulInteractiveElement + ParentElement>(
    el: E,
    scroll: Option<Scroll>,
    shown: Shown,
    (top, bottom): Inset,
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
    .child(recorder(area, shown, move |window| {
        let id = window.window_handle().window_id();
        AREAS.with_borrow_mut(|areas| {
            // Pruned only when it has doubled since the last prune, so a frame stays linear.
            if areas.len() == areas.capacity() {
                areas.retain(|(_, w, _, _)| w.strong_count() > 0);
                areas.reserve(areas.len().max(16));
            }
            areas.push((id, Rc::downgrade(&register), weak_scroll, (top, bottom)));
        });
    }))
}

/// The child that records a scroll container's visible rect into `area`. Absolute with no insets and no size, it sits
/// at the start of the content box, so it adds no scroll range; inside the container, the content mask is the part of
/// the container on screen whatever the scroll offset.
#[cfg(test)]
pub fn area_recorder(area: Area, then: impl FnOnce(&mut Window) + 'static) -> Canvas<()> {
    recorder(area, Shown::Mask, then)
}

/// [`area_recorder`] for any [`Shown`]: a wrapper's recorder fills it, so its bounds are the wrapper's box.
fn recorder(area: Area, shown: Shown, then: impl FnOnce(&mut Window) + 'static) -> Canvas<()> {
    let fills = !matches!(shown, Shown::Mask);
    let el = canvas(
        move |bounds, window, _| {
            let mask = window.content_mask().bounds;
            let rect = match &shown {
                Shown::Mask => mask,
                Shown::Box => bounds.intersect(&mask),
                // The last layout's viewport (this frame's comes after the rows); before the first, the box.
                Shown::List(list) => {
                    let view = list.viewport_bounds();
                    if has_room(view) { view } else { bounds }.intersect(&mask)
                }
            };
            area.set(has_room(rect).then_some(rect));
            then(window);
        },
        |_, _, _, _| {},
    )
    .absolute();
    if fills {
        el.top_0().left_0().size_full()
    } else {
        el.size_0()
    }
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
/// focus, it is scrolled into view, the way a browser shows a focused element: after the frame, its area scrolls
/// through its own API (a `list`'s) or by one wheel event. Mouse focus never scrolls.
pub fn reveal_focused(bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    if !window.last_input_was_keyboard() {
        return;
    }
    let id = window.window_handle().window_id();
    // A focused control draws every frame (a field while the user types): only a focus change costs anything.
    if !with_focus(id, |f| f.changed) {
        return;
    }
    let target = Seen {
        bounds,
        clip: window.content_mask().bounds,
    };
    // The areas are copied now: they live only while this frame draws.
    let area = area_holding(target, &live_areas(id));
    // A control drawn twice in a frame (a list laying out again) keeps the last place.
    let first = with_focus(id, |f| {
        f.pending = Some((target.bounds, area));
        !std::mem::replace(&mut f.requested, true)
    });
    if first {
        let handle = window.window_handle();
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| settle(window, cx));
        });
    }
}

/// After the reveal's frame: scrolls the control's area so it is in view, if it isn't.
fn settle(window: &mut Window, cx: &mut App) {
    let id = window.window_handle().window_id();
    if let Some((bounds, Some((shown, scroll)))) = with_focus(id, |f| f.pending.take())
        && let Some((at, dy)) = delta_toward(bounds, shown)
    {
        apply(at, dy, scroll.as_ref(), window, cx);
    }
}

#[derive(Default)]
struct FrameFocus {
    last: Option<WeakFocusHandle>,
    changed: bool,
    requested: bool,
    /// Where the newly focused control was drawn, and its area as seen and its scroll API.
    pending: Option<(Bounds<Pixels>, Option<SeenArea>)>,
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

/// This frame's areas in `id`: where each is on screen, the part not covered by what floats over its edges, and its
/// scroll API.
fn live_areas(id: WindowId) -> Vec<(Bounds<Pixels>, Bounds<Pixels>, Option<Scroll>)> {
    AREAS.with_borrow(|areas| {
        areas
            .iter()
            .filter(|(w, ..)| *w == id)
            .filter_map(|(_, a, s, (top, bottom))| {
                let shown = a.upgrade()?.get()?;
                let seen = Bounds::from_corners(
                    point(shown.left(), shown.top() + *top),
                    point(
                        shown.right(),
                        (shown.bottom() - *bottom).max(shown.top() + *top),
                    ),
                );
                Some((shown, seen, s.as_ref().and_then(Weak::upgrade)))
            })
            .collect()
    })
}

/// The area holding `target` (picked by where it is on screen), as the part a reader sees and its scroll API.
fn area_holding(
    target: Seen,
    areas: &[(Bounds<Pixels>, Bounds<Pixels>, Option<Scroll>)],
) -> Option<SeenArea> {
    let rects: Vec<_> = areas.iter().map(|(b, ..)| *b).collect();
    area_ix(target, &rects).map(|ix| (areas[ix].1, areas[ix].2.clone()))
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
