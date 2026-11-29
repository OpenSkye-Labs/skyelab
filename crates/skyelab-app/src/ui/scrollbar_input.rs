//! The [`super::Scrollbar`]'s mouse: hover, a thumb drag, a click on the track.

use super::scrollbar::{Bar, Scrollbar, State, notify_drag};
use super::scrollbar_motion::{ScrollbarMode, tracks_hover};
use gpui::{
    Bounds, EntityId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    ScrollEvent, Window,
};

impl Scrollbar {
    pub(super) fn listen(
        &self,
        bar: &Bar,
        area: Bounds<Pixels>,
        mode: ScrollbarMode,
        state: &State,
        view: EntityId,
        window: &mut Window,
    ) {
        let geometry = bar.geometry;
        let thumb = bar.thumb_hit;
        let visible = bar.visible;

        let (st, handle) = (state.clone(), self.handle.clone());
        window.on_mouse_event(move |event: &ScrollEvent, phase, _, cx| {
            if phase.bubble() && area.contains(&event.position) {
                let mut inner = st.get();
                let y = handle.offset().y;
                if y != inner.last_offset {
                    inner.last_offset = y;
                    inner.last_activity = Some(cx.background_executor().now());
                    st.set(inner);
                    cx.notify(view);
                }
            }
        });

        if visible {
            let (st, handle, hitbox) = (state.clone(), self.handle.clone(), bar.hitbox.clone());
            // The bar's hitbox, not its bounds, so an element above it (a menu, a dialog) keeps the press.
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                if !phase.bubble()
                    || event.button != MouseButton::Left
                    || !hitbox.is_hovered(window)
                {
                    return;
                }
                cx.stop_propagation();
                let at = event.position.y;
                if thumb.contains(&event.position) {
                    let grab = at - thumb.origin.y;
                    handle.start_drag();
                    let mut inner = st.get();
                    inner.dragged = true;
                    inner.grab = grab;
                    inner.last_update = cx.background_executor().now();
                    inner.drag_update_scheduled = false;
                    inner.drag_generation = inner.drag_generation.wrapping_add(1);
                    st.set(inner);
                    handle.set_offset(geometry.offset_at(at, grab, handle.offset()));
                } else {
                    handle.set_offset(geometry.offset_at(
                        at,
                        geometry.length / 2.,
                        handle.offset(),
                    ));
                }
                cx.notify(view);
            });
        }

        let (st, handle, hitbox) = (state.clone(), self.handle.clone(), bar.hitbox.clone());
        window.on_mouse_event(move |event: &MouseMoveEvent, _, window, cx| {
            let now = cx.background_executor().now();
            let mut inner = st.get();
            let mut notify = false;
            let on_bar = hitbox.is_hovered(window);
            if on_bar && (mode == ScrollbarMode::Hover || visible) {
                notify |= !inner.hovered;
                inner.hovered = true;
                inner.last_activity = Some(now);
            } else if inner.hovered {
                inner.hovered = false;
                inner.last_activity = Some(now);
                notify = true;
            }
            if tracks_hover(mode, visible) && on_bar && thumb.contains(&event.position) {
                if !inner.on_thumb {
                    if inner.dragged || inner.visibility.sample(now).opacity > 0. {
                        inner.last_activity = Some(now);
                    }
                    inner.on_thumb = true;
                    notify = true;
                }
            } else if inner.on_thumb {
                inner.on_thumb = false;
                notify = true;
            }
            st.set(inner);
            if inner.dragged && event.dragging() {
                // Keep the drag from selecting text under it.
                cx.stop_propagation();
                let offset = geometry.offset_at(event.position.y, inner.grab, handle.offset());
                if handle.offset() != offset {
                    handle.set_offset(offset);
                    notify = true;
                }
                if notify {
                    notify_drag(&st, now, view, window, cx);
                }
                return;
            }
            if notify {
                cx.notify(view);
            }
        });

        let (st, handle) = (state.clone(), self.handle.clone());
        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
            let mut inner = st.get();
            if phase.bubble() && event.button == MouseButton::Left && inner.dragged {
                handle.set_offset(geometry.offset_at(
                    event.position.y,
                    inner.grab,
                    handle.offset(),
                ));
                handle.end_drag();
                inner.end_drag(cx.background_executor().now());
                st.set(inner);
                cx.notify(view);
            }
        });
    }
}
