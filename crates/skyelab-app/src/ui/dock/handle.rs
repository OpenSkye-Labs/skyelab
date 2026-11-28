//! A dock's resize handle: the band along the dock's inner edge that a drag resizes it by, and what it paints, a
//! hairline at rest and a pill that grows and firms up as the pointer hovers, presses and drags. What a drag resizes
//! is the skin's (`skin.rs`); the band only starts GPUI's drag and tracks how far the pointer has gone.

use crate::ui::ActiveTheme as _;
use crate::ui::motion::{FADE_FAST, ease_out_quad_bezier};
use gpui::{
    AnyElement, App, Axis, Div, ElementId, HitboxBehavior, InteractiveElement as _, IntoElement,
    MouseButton, MouseDownEvent, MouseExitEvent, MouseMoveEvent, MouseUpEvent, ParentElement as _,
    Pixels, Stateful, Styled as _, Window, canvas, deferred, div, prelude::FluentBuilder as _, px,
};
use gpui_base::{Transition, transition};
use std::{cell::Cell, rc::Rc};

/// How thick the pill is across the divider.
const PILL: Pixels = px(3.);
/// The hairline, the dock's outermost pixel.
const LINE: Pixels = px(1.);
/// Grab room inward of the hairline.
const PAD: Pixels = px(4.);
/// How deep the band reaches into its dock.
pub const HANDLE_DEPTH: Pixels = px(5.); // LINE + PAD

/// The edge of its dock a handle hugs: `Leading` is where the axis starts (left, top).
#[derive(Clone, Copy, Debug)]
pub(super) enum Edge {
    Leading,
    Trailing,
}

/// How far the pointer has gone with a handle. A drag leaves the 5 px band within a frame, so hover can't stand in
/// for `Dragging`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum HandleState {
    #[default]
    Idle,
    Hovered,
    /// Down on the band, not moved yet.
    Pressed,
    Dragging,
}

impl HandleState {
    fn active(self) -> bool {
        matches!(self, Self::Pressed | Self::Dragging)
    }
}

/// The band hugging `edge` inside its (relative) dock, `axis` being the axis it resizes along. It occludes what is
/// under it; the caller adds the drag with `on_drag`.
pub(super) fn resize_handle(
    id: impl Into<ElementId>,
    axis: Axis,
    edge: Edge,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let id = id.into();
    // Kept only while the band is drawn, so a dock closed mid-hover or mid-press reopens at rest.
    let key = ElementId::NamedChild(id.clone().into(), "state".into());
    let state = window.use_keyed_state(key, cx, |_, _| Rc::<Cell<HandleState>>::default());
    let state = state.read(cx).clone();
    band(id.clone(), axis, edge)
        .child(render(id, axis, state.get(), window, cx))
        .child(tracker(state))
}

/// The empty band: where it sits, its size and its cursor.
pub(super) fn band(id: impl Into<ElementId>, axis: Axis, edge: Edge) -> Stateful<Div> {
    let band = div().id(id).occlude().absolute().flex_shrink_0();
    match axis {
        Axis::Horizontal => band
            .cursor_col_resize()
            .top_0()
            .h_full()
            .w(HANDLE_DEPTH)
            .map(|b| match edge {
                Edge::Leading => b.left_0().pr(PAD),
                Edge::Trailing => b.right_0().pl(PAD),
            }),
        _ => band
            .cursor_row_resize()
            .left_0()
            .w_full()
            .h(HANDLE_DEPTH)
            .map(|b| match edge {
                Edge::Leading => b.top_0().pb(PAD),
                Edge::Trailing => b.bottom_0().pt(PAD),
            }),
    }
}

/// Moves `state` along with the pointer. Hover and press are read from this hitbox, not the band's bounds, so a sheet
/// painted over the band hides it; inserted by a child, it sits over the band's own occluding one.
fn tracker(state: Rc<Cell<HandleState>>) -> impl IntoElement {
    let set = |state: &Cell<HandleState>, next: HandleState, window: &mut Window| {
        if state.replace(next) != next {
            window.refresh();
        }
    };
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            let (s, h) = (state.clone(), hitbox.clone());
            window.on_mouse_event(move |e: &MouseDownEvent, phase, window, _| {
                if phase.bubble()
                    && e.button == MouseButton::Left
                    && h.is_hovered_at(e.position, window)
                {
                    set(&s, HandleState::Pressed, window);
                }
            });
            let (s, h) = (state.clone(), hitbox.clone());
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                // The button came up where the window never heard it: end the drag.
                if phase.capture()
                    && e.pressed_button != Some(MouseButton::Left)
                    && s.get().active()
                {
                    set(&s, HandleState::Idle, window);
                    cx.stop_active_drag(window);
                }
                if !phase.bubble() {
                    return;
                }
                let next = match s.get() {
                    pressed if pressed.active() => HandleState::Dragging,
                    _ if h.is_hovered_at(e.position, window) => HandleState::Hovered,
                    _ => HandleState::Idle,
                };
                set(&s, next, window);
            });
            let s = state.clone();
            window.on_mouse_event(move |_: &MouseExitEvent, phase, window, cx| {
                if phase.capture() && s.get().active() {
                    set(&s, HandleState::Idle, window);
                    cx.stop_active_drag(window);
                }
            });
            window.on_mouse_event(move |e: &MouseUpEvent, phase, window, _| {
                if phase.capture() && state.get().active() {
                    // Released on the band, it stays hovered rather than blinking off for a frame.
                    let next = match hitbox.is_hovered_at(e.position, window) {
                        true => HandleState::Hovered,
                        false => HandleState::Idle,
                    };
                    set(&state, next, window);
                }
            });
        },
    )
    .absolute()
    .inset_0()
}

/// The pill's length and opacity at each level of engagement; at rest only the hairline shows.
fn pill(state: HandleState) -> (Pixels, f32) {
    match state {
        HandleState::Idle => (px(0.), 0.),
        HandleState::Hovered => (px(20.), 0.35),
        HandleState::Pressed => (px(28.), 0.6),
        HandleState::Dragging => (px(44.), 0.9),
    }
}

/// The hairline and its pill. Its animation is keyed by the band's `id`: it runs while the dock draws, outside the
/// band's element, so a plain key would give every dock's handle one shared pill.
pub(super) fn render(
    id: ElementId,
    axis: Axis,
    state: HandleState,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let (to_len, to_opacity) = pill(state);
    let policy = Transition::new(FADE_FAST).easing(ease_out_quad_bezier());
    // Sampled every frame, moving or not, so the next hover starts from where the pill really is.
    let len = transition(
        (id.clone(), "dock-handle-pill-length"),
        to_len,
        policy.clone(),
        window,
        cx,
    );
    let opacity = transition(
        (id, "dock-handle-pill-opacity"),
        to_opacity,
        policy,
        window,
        cx,
    )
    .clamp(0., 1.);
    let theme = cx.theme();
    div()
        .flex_none()
        .flex()
        .debug_selector(|| "dock-handle-line".into())
        .bg(theme.border)
        .map(|d| match axis {
            Axis::Horizontal => d.w(LINE).h_full().items_center(),
            _ => d.h(LINE).w_full().items_start().justify_center(),
        })
        .when(len > px(0.5), |d| {
            let pill = div()
                .flex_none()
                .rounded_full()
                .debug_selector(|| "dock-handle-pill".into())
                .bg(theme.muted_foreground)
                .opacity(opacity)
                // Centered across the hairline by hand: flex can't center an item that overflows it.
                .map(|p| match axis {
                    Axis::Horizontal => p.w(PILL).h(len).ml((PILL - LINE) * -0.5),
                    _ => p.h(PILL).w(len).mt((PILL - LINE) * -0.5),
                });
            // A dock edge's pill overhangs the dock's clip: deferred, it keeps its outer pixel.
            d.child(deferred(pill))
        })
        .into_any_element()
}
