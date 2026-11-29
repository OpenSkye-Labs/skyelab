//! A plain mouse wheel over the tab bar scrolls the tabs sideways. A wheel has only a vertical axis, and the strip
//! scrolls only horizontally (`restrict_scroll_to_axis`), so without this a wheel over an overflowing bar does nothing.

use gpui::{
    App, Bounds, Element, ElementId, GlobalElementId, Hitbox, HitboxBehavior, InspectorElementId,
    LayoutId, Pixels, Position, ScrollDelta, ScrollEvent, ScrollHandle, Style, Window, px,
    relative,
};

/// An invisible layer over its parent, a sibling of the scrolled strip so it doesn't move with it. Only an
/// unoccluded wheel's vertical lines are taken, and only while the strip can move that way; everything else (a
/// trackpad, a horizontal wheel, a strip at its edge) goes on to the strip or the parent.
pub(super) struct SidewaysWheel {
    scroll: ScrollHandle,
}

impl SidewaysWheel {
    pub(super) fn new(scroll: &ScrollHandle) -> Self {
        Self {
            scroll: scroll.clone(),
        }
    }
}

impl Element for SidewaysWheel {
    type RequestLayoutState = ();
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        None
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
        let mut style = Style {
            position: Position::Absolute,
            flex_grow: 1.0,
            flex_shrink: 1.0,
            ..Style::default()
        };
        style.inset.top = px(0.).into();
        style.inset.left = px(0.).into();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, None, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        _: &mut App,
    ) -> Hitbox {
        window.insert_hitbox(bounds, HitboxBehavior::Normal)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        hitbox: &mut Hitbox,
        window: &mut Window,
        _: &mut App,
    ) {
        let (view, scroll, hitbox) = (window.current_view(), self.scroll.clone(), hitbox.id);
        let line_height = window.line_height();
        window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
            // The capture phase, so an ancestor scroller can't take the wheel first; never under an occluding layer.
            if !(phase.capture() && hitbox.should_handle_scroll(window)) {
                return;
            }
            let ScrollDelta::Lines(lines) = event.delta else {
                return;
            };
            if lines.x != 0. || lines.y == 0. || !lines.y.is_finite() {
                return;
            }
            let viewport = scroll.bounds().size.width;
            // Written as gpui-base's content-size difference, so an offset clamped at the end lands on the same pixel.
            let max = ((scroll.max_offset().x + viewport) - viewport).max(px(0.));
            let mut offset = scroll.offset();
            let current = offset.x.clamp(-max, px(0.));
            let next = (current + line_height * lines.y).clamp(-max, px(0.));
            if next == current {
                return;
            }
            offset.x = next;
            scroll.set_offset(offset);
            cx.notify(view);
            cx.stop_propagation();
        });
    }
}
