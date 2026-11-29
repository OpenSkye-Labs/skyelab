use super::state::State;
use gpui::{
    AnyElement, App, Bounds, Element, ElementId, Entity, GlobalElementId, HitboxBehavior,
    InspectorElementId, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, ScrollEvent, Style, Window, px,
};

/// Starts the window's selection frame and listens to the mouse. Drawn before the window's content.
pub(crate) struct Layer {
    pub(crate) state: Entity<State>,
    pub(crate) active_layer: usize,
}

fn zero_size(window: &mut Window, cx: &mut App) -> LayoutId {
    let style = Style {
        position: gpui::Position::Absolute,
        ..Style::default()
    };
    window.request_layout(style, [], cx)
}

impl Element for Layer {
    type RequestLayoutState = ();
    type PrepaintState = ();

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
        (zero_size(window, cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut Window,
        cx: &mut App,
    ) {
        let active = self.active_layer;
        self.state.update(cx, |s, _| s.frame_start(active));
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        _: &mut App,
    ) {
        listen(&self.state, window);
    }
}

fn in_viewport(at: gpui::Point<Pixels>, window: &Window) -> bool {
    Bounds::new(gpui::Point::default(), window.viewport_size()).contains(&at)
}

fn listen(state: &Entity<State>, window: &mut Window) {
    let down = state.downgrade();
    window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
        let Some(state) = down.upgrade() else { return };
        if e.button != MouseButton::Left
            || !in_viewport(e.position, window)
            || state.read(cx).keeps_at(window)
        {
            return;
        }
        if phase.capture() {
            let s = state.read(cx);
            let ours = s.on_text(e.position, window) || s.holds_text();
            let cleared = state.update(cx, |s, _| {
                s.suppressed = false;
                s.press_ours = ours;
                !(e.modifiers.shift && ours) && s.clear()
            });
            if cleared {
                window.refresh();
            }
            return;
        }
        let (ours, suppressed) = {
            let s = state.read(cx);
            (s.press_ours, s.suppressed)
        };
        if !ours || suppressed {
            return;
        }
        let focus = state.update(cx, |s, _| {
            match e.click_count {
                1 => s.begin(e.position, e.modifiers.shift),
                n => s.select_unit(e.position, n),
            }
            s.focus.clone()
        });
        if window.focused(cx).is_none() {
            window.focus(&focus, cx);
        }
        window.refresh();
    });
    let moved = state.downgrade();
    window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
        let Some(state) = moved.upgrade() else { return };
        let left = e.pressed_button == Some(MouseButton::Left);
        if phase.capture() && !left {
            state.update(cx, |s, _| {
                s.selecting = false;
                s.scroll.stop();
            });
        } else if phase.bubble() && left && state.read(cx).selecting {
            state.update(cx, |s, _| s.extend_to(e.position));
            super::scroll::follow(&state, e.position, window, cx);
            window.refresh();
        }
    });
    // A scroll under a held drag moves its end to the pointer, reading the rows the last frame drew (gpui-base's rule).
    let scrolled = state.downgrade();
    window.on_mouse_event(move |_: &ScrollEvent, phase, window, cx| {
        let Some(state) = scrolled.upgrade() else {
            return;
        };
        if phase.bubble() && state.read(cx).selecting {
            let at = window.mouse_position();
            state.update(cx, |s, _| s.extend_to(at));
            window.refresh();
        }
    });
    let up = state.downgrade();
    window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| {
        if phase.bubble()
            && e.button == MouseButton::Left
            && let Some(state) = up.upgrade()
        {
            let was = state.read(cx).selecting;
            if was && state.update(cx, |s, _| s.end()) {
                window.refresh();
            }
        }
    });
}

/// Marks texts drawn inside `child` as a dialog's: while a dialog is open, a selection lives among those only.
pub(crate) struct DialogTexts {
    pub(crate) child: AnyElement,
}

fn shift_layer(window: &Window, cx: &mut App, by: isize) {
    if let Some(state) = super::state_of(window, cx) {
        state.update(cx, |s, _| s.layer = s.layer.saturating_add_signed(by));
    }
}

impl Element for DialogTexts {
    type RequestLayoutState = ();
    type PrepaintState = ();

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
        (self.child.request_layout(window, cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        shift_layer(window, cx, 1);
        self.child.prepaint(window, cx);
        shift_layer(window, cx, -1);
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

pub(super) struct Keep {
    pub(super) id: ElementId,
}

impl Element for Keep {
    type RequestLayoutState = ();
    type PrepaintState = ();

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
        // Absolute with no inset starts after the parent's padding yet keeps its size: pin it to the corner.
        let mut style = Style {
            position: gpui::Position::Absolute,
            ..Style::default()
        };
        style.inset.top = px(0.).into();
        style.inset.left = px(0.).into();
        style.size = gpui::size(gpui::relative(1.).into(), gpui::relative(1.).into());
        (window.request_layout(style, [], cx), ())
    }
    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        if let (Some(id), Some(state)) = (id, super::state_of(window, cx)) {
            state.update(cx, |s, _| s.keeps.insert(id.clone(), hitbox));
        }
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }
}
