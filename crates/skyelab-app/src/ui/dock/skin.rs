//! Our dock look: each dock's resize handle and the closed bottom dock's strip. Tab groups are drawn by `tabs.rs`.

use super::handle::{Edge, HandleState};
use super::{
    CLOSED_BOTTOM_STRIP, DockArea, DockAreaRenderer, DockContext, DockPlacement, TabGroupRenderer,
};
use gpui::{
    AnyElement, App, AppContext as _, Context, Empty, IntoElement, MouseButton, MouseMoveEvent,
    MouseUpEvent, ParentElement as _, Pixels, Render, StatefulInteractiveElement as _, Styled as _,
    Window, canvas, div, px,
};
use std::{cell::Cell, rc::Rc};

/// Our dock look.
pub struct Skin {
    /// The dock whose handle is being dragged; only one can be.
    resizing: Rc<Cell<Option<DockPlacement>>>,
    /// Each dock's handle state (left, right, bottom, center); the skin lives as long as the area.
    handles: [Rc<Cell<HandleState>>; 4],
}

impl Skin {
    pub fn new(_: &mut Context<DockArea>) -> Rc<Self> {
        Rc::new(Self {
            resizing: Rc::default(),
            handles: Default::default(),
        })
    }
}

/// What a dock's resize handle drags; the handle itself is the affordance.
#[derive(Clone)]
struct ResizeDock;

impl Render for ResizeDock {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

impl DockAreaRenderer for Skin {
    fn closed_dock_extent(&self, placement: DockPlacement) -> Pixels {
        match placement {
            DockPlacement::Bottom => CLOSED_BOTTOM_STRIP,
            _ => px(0.),
        }
    }

    fn render_dock(
        &self,
        dock: &DockContext,
        content: AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        div()
            .flex()
            .size_full()
            .relative()
            .child(content)
            .child(self.resize_handle(dock, window, cx))
            .child(self.resize_tracker(dock))
            .into_any_element()
    }

    fn tab_group_renderer(&self) -> Rc<dyn TabGroupRenderer> {
        Rc::new(super::tabs::Tabs::default())
    }
}

impl Skin {
    fn resize_handle(
        &self,
        dock: &DockContext,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement + use<> {
        let placement = dock.placement();
        // One id per dock: they render under one stateful parent, and a shared id would share their drag state.
        let id = match placement {
            DockPlacement::Left => "resize-handle-left",
            DockPlacement::Right => "resize-handle-right",
            DockPlacement::Bottom => "resize-handle-bottom",
            DockPlacement::Center => "resize-handle-center",
        };
        // The dock clips to its box, so each handle hugs the dock's edge toward the center.
        let (edge, slot) = match placement {
            DockPlacement::Left => (Edge::Trailing, 0),
            DockPlacement::Right => (Edge::Leading, 1),
            DockPlacement::Bottom => (Edge::Leading, 2),
            DockPlacement::Center => (Edge::Leading, 3),
        };
        let (state, resizing) = (self.handles[slot].clone(), self.resizing.clone());
        super::handle::resize_handle(id, placement.axis(), edge, state, window, cx).on_drag(
            ResizeDock,
            move |drag, _, _, cx| {
                cx.stop_propagation();
                resizing.set(Some(placement));
                cx.new(|_| drag.clone())
            },
        )
    }
}

impl Skin {
    /// Turns the window's pointer moves into a dock resize while a handle is dragged: the pointer leaves the handle,
    /// so only window-level listeners, registered at paint, can follow it.
    fn resize_tracker(&self, dock: &DockContext) -> impl IntoElement + use<> {
        let (dock, resizing) = (dock.clone(), self.resizing.clone());
        canvas(
            |_, _, _| (),
            move |_, (), window, _| {
                let placement = dock.placement();
                let (moved, moving) = (dock.clone(), resizing.clone());
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                    if !phase.bubble() || moving.get() != Some(placement) {
                        return;
                    }
                    if e.pressed_button == Some(MouseButton::Left) {
                        moved.resize_to(e.position, window, cx);
                    } else {
                        // The release never reached the window: end where the drag left the dock.
                        moving.set(None);
                        moved.end_resize(window, cx);
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                    if !phase.bubble() || resizing.get() != Some(placement) {
                        return;
                    }
                    resizing.set(None);
                    dock.end_resize(window, cx);
                });
            },
        )
    }
}
