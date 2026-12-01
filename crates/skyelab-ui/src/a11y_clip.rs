//! GPUI gives an accessibility node its layout bounds, unclipped, so a tab scrolled under a strip's edge (beneath the
//! header buttons) read as on-screen (#186). [`a11y_clipped`] wraps an element without adding a layout or
//! accessibility node and reports only the part its clip shows: none, at the clip's edge, for an element scrolled out.
//! The node is written before the element prepaints, so it carries the last frame's clip (a scroll redraws anyway).

use gpui::{
    A11ySubtreeBuilder, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId,
    InteractiveElement, Interactivity, LayoutId, Pixels, Role, Window, accesskit,
};
use std::{cell::Cell, rc::Rc};

/// The clip the element was drawn in last frame, and the window's scale then.
pub type Shown = Rc<Cell<Option<(Bounds<Pixels>, f32)>>>;

pub struct A11yClipped<E> {
    inner: E,
    shown: Shown,
}

/// Wraps `inner`, reporting its accessibility bounds clipped as last drawn. `shown` must outlive a frame (keep it in
/// the caller's state). Call it last in a builder chain.
pub fn a11y_clipped<E>(inner: E, shown: Shown) -> A11yClipped<E> {
    A11yClipped { inner, shown }
}

/// `bounds` cut to `clip`, in AccessKit's device pixels; an element wholly outside keeps no width or height.
fn visible_rect(bounds: Bounds<Pixels>, clip: Bounds<Pixels>, scale: f32) -> accesskit::Rect {
    let px = |p: Pixels| f64::from(f32::from(p) * scale);
    let x0 = bounds.left().max(clip.left()).min(clip.right());
    let x1 = bounds.right().min(clip.right()).max(x0);
    let y0 = bounds.top().max(clip.top()).min(clip.bottom());
    let y1 = bounds.bottom().min(clip.bottom()).max(y0);
    accesskit::Rect {
        x0: px(x0),
        y0: px(y0),
        x1: px(x1),
        y1: px(y1),
    }
}

impl<E: InteractiveElement> InteractiveElement for A11yClipped<E> {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.inner.interactivity()
    }
}

impl<E: Element> Element for A11yClipped<E> {
    type RequestLayoutState = E::RequestLayoutState;
    type PrepaintState = E::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        self.inner.id()
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.inner.source_location()
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.inner.request_layout(id, inspector, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        // The clip its parents set: the strip's own box, whatever the scroll.
        self.shown
            .set(Some((window.content_mask().bounds, window.scale_factor())));
        self.inner
            .prepaint(id, inspector, bounds, layout, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.inner
            .paint(id, inspector, bounds, layout, prepaint, window, cx)
    }

    fn a11y_role(&self) -> Option<Role> {
        self.inner.a11y_role()
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        self.inner.write_a11y_info(node);
        if let (Some((clip, scale)), Some(laid)) = (self.shown.get(), node.bounds()) {
            // The node's own bounds are this frame's layout; the clip is last frame's.
            let bounds = Bounds::from_corners(
                gpui::point(
                    Pixels::from((laid.x0 / f64::from(scale)) as f32),
                    Pixels::from((laid.y0 / f64::from(scale)) as f32),
                ),
                gpui::point(
                    Pixels::from((laid.x1 / f64::from(scale)) as f32),
                    Pixels::from((laid.y1 / f64::from(scale)) as f32),
                ),
            );
            node.set_bounds(visible_rect(bounds, clip, scale));
        }
    }

    fn a11y_synthetic_children(
        &mut self,
        prepaint: &mut Self::PrepaintState,
        builder: &mut A11ySubtreeBuilder,
    ) {
        self.inner.a11y_synthetic_children(prepaint, builder);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, px, size};

    fn b(x: f32, w: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(0.)), size(px(w), px(30.)))
    }

    #[test]
    fn a_node_reports_only_the_part_its_clip_shows() {
        let strip = b(100., 200.);
        // Half past the right edge: only its shown half.
        let r = visible_rect(b(250., 100.), strip, 2.);
        assert_eq!((r.x0, r.x1), (500., 600.));
        // Wholly under the header buttons, past the edge: no width, at the edge.
        let r = visible_rect(b(320., 80.), strip, 1.);
        assert_eq!((r.x0, r.x1), (300., 300.));
        // Scrolled out on the left: no width, at the left edge.
        let r = visible_rect(b(0., 60.), strip, 1.);
        assert_eq!((r.x0, r.x1), (100., 100.));
        // Inside: unchanged.
        let r = visible_rect(b(120., 50.), strip, 1.);
        assert_eq!((r.x0, r.x1, r.y0, r.y1), (120., 170., 0., 30.));
    }

    #[test]
    fn the_last_clip_replaces_the_layout_bounds() {
        let shown: Shown = Rc::default();
        shown.set(Some((b(100., 200.), 1.)));
        let el = a11y_clipped(gpui::div(), shown);
        let mut node = accesskit::Node::new(Role::Tab);
        node.set_bounds(accesskit::Rect {
            x0: 320.,
            y0: 0.,
            x1: 400.,
            y1: 30.,
        });
        el.write_a11y_info(&mut node);
        let r = node.bounds().expect("bounds");
        assert_eq!(
            (r.x0, r.x1),
            (300., 300.),
            "OFFSCREEN_REPORTED_SHOWN: {r:?}"
        );
    }
}
