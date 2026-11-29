//! [`ScrollBounce`]: a scroll area's vertical wheel, with the stretch past its ends that macOS scroll views draw.

use super::ScrollbarHandle;
use super::overscroll::Overscroll;
use gpui::{
    AnyElement, App, Bounds, ContentMask, DispatchPhase, Element, ElementId, Global,
    GlobalElementId, Hitbox, HitboxBehavior, HitboxId, InspectorElementId, IntoElement, LayoutId,
    OngoingScroll, Pixels, ScrollDelta, ScrollEvent, Window, point, px,
};
use std::{cell::RefCell, rc::Rc};

/// Takes over the vertical wheel of `child`, whose scroll handle is `handle`. On macOS a trackpad stretches the
/// content past its ends and it springs back; elsewhere, and for line deltas or under Reduce Motion, it only scrolls,
/// clamped. Keep fixed chrome (the scrollbar) outside it. Of nested areas, the innermost under the pointer takes the
/// whole wheel event.
pub struct ScrollBounce {
    id: ElementId,
    handle: Rc<dyn ScrollbarHandle>,
    child: AnyElement,
}

impl ScrollBounce {
    pub fn new<H: ScrollbarHandle + Clone>(
        id: impl Into<ElementId>,
        handle: &H,
        child: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            handle: Rc::new(handle.clone()),
            child: child.into_any_element(),
        }
    }
}

pub(super) const BOUNCES: bool = cfg!(target_os = "macos");

#[derive(Default)]
struct State {
    overscroll: Overscroll,
    ongoing_scroll: OngoingScroll,
}

/// The innermost area under the pointer that would scroll for the current wheel event. Capture runs outside in, so
/// the last to write before its children paint is the innermost; each then acts only if it is still the one written.
#[derive(Default)]
struct ScrollOwner(Option<HitboxId>);

impl Global for ScrollOwner {}

/// How far the content can scroll: `content_size` is the viewport plus that.
fn max_scroll(handle: &dyn ScrollbarHandle) -> Pixels {
    (handle.content_size().height - handle.viewport_bounds().size.height).max(px(0.))
}

#[doc(hidden)]
pub struct Prepainted {
    state: Rc<RefCell<State>>,
    hitbox: Hitbox,
}

impl Element for ScrollBounce {
    type RequestLayoutState = ();
    type PrepaintState = Prepainted;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Prepainted {
        let id = id.expect("ScrollBounce has an id");
        let state = window.with_element_state(id, |state: Option<Rc<RefCell<State>>>, _| {
            let state = state.unwrap_or_default();
            (state.clone(), state)
        });
        let offset = {
            let mut state = state.borrow_mut();
            if !BOUNCES || cx.reduce_motion() {
                *state = State::default();
            }
            if max_scroll(self.handle.as_ref()) <= px(0.) {
                state.overscroll.reset();
            }
            if state.overscroll.step(cx.background_executor().now()) {
                window.request_animation_frame();
            }
            state.overscroll.offset()
        };
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            window.with_element_offset(point(px(0.), px(offset)), |window| {
                self.child.prepaint(window, cx);
            });
        });
        // The child's fresh metrics can end the overflow mid-stretch: drop it and draw the content back in place.
        if max_scroll(self.handle.as_ref()) <= px(0.) {
            let mut state = state.borrow_mut();
            let displaced = state.overscroll.offset() != 0.;
            state.overscroll.reset();
            if displaced {
                window.request_animation_frame();
            }
        }
        Prepainted { state, hitbox }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        prepainted: &mut Prepainted,
        window: &mut Window,
        cx: &mut App,
    ) {
        let hitbox = prepainted.hitbox.id;
        let handle = self.handle.clone();
        window.on_mouse_event(move |_: &ScrollEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture
                && hitbox.should_handle_scroll(window)
                && max_scroll(handle.as_ref()) > px(0.)
            {
                cx.default_global::<ScrollOwner>().0 = Some(hitbox);
            }
        });
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            self.child.paint(window, cx)
        });
        // After the children, so the areas inside act first.
        let bounces = BOUNCES && !cx.reduce_motion();
        let state = prepainted.state.clone();
        let handle = self.handle.clone();
        let view = window.current_view();
        window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
            let owns = cx
                .try_global::<ScrollOwner>()
                .is_some_and(|owner| owner.0 == Some(hitbox));
            if phase != DispatchPhase::Capture || !hitbox.should_handle_scroll(window) || !owns {
                return;
            }
            let mut delta = event.delta.pixel_delta(window.line_height());
            let mut state = state.borrow_mut();
            state.ongoing_scroll.filter(&mut delta, event.touch_phase);
            let max = max_scroll(handle.as_ref());
            if max <= px(0.) {
                state.overscroll.reset();
                return;
            }
            let now = cx.background_executor().now();
            if delta.x.abs() > delta.y.abs() {
                state.overscroll.touch_phase(event.touch_phase, now);
                return;
            }
            let before = handle.offset();
            let changed = if !bounces || matches!(event.delta, ScrollDelta::Lines(_)) {
                let displaced = state.overscroll.offset() != 0.;
                state.overscroll.reset();
                let mut offset = before;
                offset.y = (before.y + delta.y).clamp(-max, px(0.));
                handle.set_offset(offset);
                displaced
            } else {
                let extent = bounds.size.height.as_f32();
                state
                    .overscroll
                    .packet(delta.y.as_f32(), event.touch_phase, extent, now, |dy| {
                        let before = handle.offset();
                        let mut offset = before;
                        let requested = before.y + px(dy);
                        offset.y = requested.clamp(-max, px(0.));
                        handle.set_offset(offset);
                        // Only clamping leaves input unused; a subtraction would leave a rounding residue.
                        if offset.y == requested {
                            dy
                        } else {
                            (offset.y - before.y).as_f32()
                        }
                    })
            };
            let scrolled = handle.offset() != before;
            drop(state);
            cx.stop_propagation();
            if changed || scrolled {
                cx.notify(view);
            }
        });
    }
}
