use super::band;
use super::state::{Item, Run};
use crate::ui::ActiveTheme as _;
use gpui::{
    App, BorderStyle, Bounds, Corners, Edges, Element, ElementId, GlobalElementId, Hitbox,
    HitboxBehavior, InspectorElementId, LayoutId, PaintQuad, Pixels, SharedString, StyledText,
    Window, transparent_black,
};

/// A run of text the user can select with the mouse and copy with Cmd-C.
pub struct SelectableText {
    id: ElementId,
    text: SharedString,
    styled: StyledText,
}

impl SelectableText {
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        let text = text.into();
        Self {
            id: id.into(),
            styled: StyledText::new(text.clone()),
            text,
        }
    }
}

impl Element for SelectableText {
    type RequestLayoutState = ();
    type PrepaintState = Option<Hitbox>;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        self.styled.request_layout(id, inspector, window, cx)
    }
    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Hitbox> {
        self.styled
            .prepaint(id, inspector, bounds, &mut (), window, cx);
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        if let (Some(key), Some(state)) = (id, super::state_of(window, cx)) {
            let (text, layout, hitbox) = (
                self.text.clone(),
                self.styled.layout().clone(),
                hitbox.clone(),
            );
            state.update(cx, |s, _| {
                s.items.push(Item {
                    key: key.clone(),
                    layer: s.layer,
                    runs: vec![Run {
                        text,
                        layout,
                        cell: None,
                        group: 0,
                        flow: false,
                    }],
                    copy: None,
                    bounds,
                    hitbox,
                })
            });
        }
        Some(hitbox)
    }
    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut Option<Hitbox>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let range = id
            .zip(super::state_of(window, cx))
            .and_then(|(key, state)| state.read(cx).range_of(key, 0));
        if let Some(range) = range {
            let color = cx.theme().selection;
            for quad in band::quads(self.styled.layout(), range) {
                window.paint_quad(PaintQuad {
                    bounds: quad,
                    background: color.into(),
                    corner_radii: Corners::default(),
                    border_widths: Edges::default(),
                    border_color: transparent_black(),
                    border_style: BorderStyle::default(),
                });
            }
        }
        self.styled
            .paint(id, inspector, bounds, &mut (), &mut (), window, cx);
    }
}
