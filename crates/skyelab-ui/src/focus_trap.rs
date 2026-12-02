//! Focus traps: a modal drawn in a window's own tree (Settings) keeps Tab and Shift-Tab inside itself.
//!
//! `.focus_trap(id, &handle)` makes the element track `handle` and registers it while it is laid out. The window root's
//! Tab handler asks [`active`] for the innermost drawn trap that holds the focus, and [`advance`] walks GPUI's tab
//! order until the focus is back inside it.

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, FocusHandle, Global, GlobalElementId,
    InteractiveElement, Interactivity, LayoutId, ParentElement, Pixels, StatefulInteractiveElement,
    StyleRefinement, Styled, WeakFocusHandle, Window,
};
use std::collections::HashMap;
use std::rc::Rc;

/// Where a modal's keys go when the guard moves them into it; without one, its first stop.
pub type Landing = Rc<dyn Fn(&mut Window, &mut App)>;

struct Entry {
    focus: WeakFocusHandle,
    modal: bool,
    land: Option<Landing>,
}

/// Every trap laid out so far, by element id; a trap whose handle was dropped is pruned at the next registration.
#[derive(Default)]
struct Traps(HashMap<GlobalElementId, Entry>);

impl Global for Traps {}

pub trait FocusTrapExt:
    InteractiveElement + ParentElement + Styled + Element + Sized + 'static
{
    /// Tab and Shift-Tab cycle inside this element while the focus is in it; the element tracks `focus`.
    fn focus_trap(self, id: impl Into<ElementId>, focus: &FocusHandle) -> FocusTrap<Self> {
        FocusTrap {
            id: id.into(),
            base: self.track_focus(focus),
            focus: focus.clone(),
            modal: false,
            land: None,
        }
    }

    /// A [`Self::focus_trap`] over a modal layer (a sheet, Settings): while it is drawn, no key reaches anything
    /// outside it ([`crate::modal_guard`]).
    fn modal_trap(self, id: impl Into<ElementId>, focus: &FocusHandle) -> FocusTrap<Self> {
        FocusTrap {
            modal: true,
            ..self.focus_trap(id, focus)
        }
    }
}

impl<E: InteractiveElement + ParentElement + Styled + Element + 'static> FocusTrapExt for E {}

/// The innermost drawn trap holding the focus: a child trap wins over its ancestor, whichever registered first.
pub fn active(window: &Window, cx: &App) -> Option<FocusHandle> {
    let mut active: Option<FocusHandle> = None;
    for entry in cx.try_global::<Traps>()?.0.values() {
        let Some(trap) = entry.focus.upgrade() else {
            continue;
        };
        if trap.contains_focused(window, cx)
            && active
                .as_ref()
                .is_none_or(|current| current.contains(&trap, window))
        {
            active = Some(trap);
        }
    }
    active
}

/// The modal traps drawn in `window`'s last frame, with their landings.
pub(crate) fn drawn_modals(window: &Window, cx: &App) -> Vec<(FocusHandle, Option<Landing>)> {
    cx.try_global::<Traps>().map_or_else(Vec::new, |traps| {
        traps
            .0
            .values()
            .filter(|e| e.modal)
            .filter_map(|e| Some((e.focus.upgrade()?, e.land.clone())))
            .filter(|(trap, _)| trap.is_rendered(window))
            .collect()
    })
}

/// Moves the focus one stop with `step` (`Window::focus_next` / `focus_prev`), kept inside the active trap.
///
/// It walks at most one cycle of the tab order, whatever the number of stops behind the trap, and ends at the first
/// repeated stop: GPUI's order can cycle short of the whole window. When no stop in the trap is reachable, the trap's
/// own handle takes the focus.
pub fn advance(window: &mut Window, cx: &mut App, step: fn(&mut Window, &mut App)) {
    let Some(trap) = active(window, cx) else {
        step(window, cx);
        return;
    };
    step(window, cx);
    stay_inside(&trap, window, cx, step);
}

/// Tab (`back` false) or Shift-Tab, as the window root runs it: [`advance`], walking undrawn list rows
/// ([`crate::list_walk`]). A press made while a row is being drawn for the last one waits its turn.
pub fn advance_dir(window: &mut Window, cx: &mut App, back: bool) {
    if crate::list_walk::queue_behind_replay(window, back) {
        return;
    }
    replay(window, cx, back);
}

/// [`advance_dir`] without the queue: a press replayed once the row it waited for is drawn.
pub(crate) fn replay(window: &mut Window, cx: &mut App, back: bool) {
    let step = if back {
        Window::focus_prev
    } else {
        Window::focus_next
    };
    let trap = active(window, cx);
    if !crate::list_walk::step(window, cx, back, step) {
        return;
    }
    if let Some(trap) = trap {
        stay_inside(&trap, window, cx, step);
    }
}

/// After one step: steps on until the focus is back inside `trap`.
pub(crate) fn stay_inside(
    trap: &FocusHandle,
    window: &mut Window,
    cx: &mut App,
    step: fn(&mut Window, &mut App),
) {
    let mut visited = Vec::new();
    while !trap.contains_focused(window, cx) {
        let focused = window.focused(cx);
        if visited.contains(&focused) {
            trap.focus(window, cx);
            break;
        }
        visited.push(focused);
        step(window, cx);
    }
}

/// The element [`FocusTrapExt::focus_trap`] returns: the wrapped element under the trap's id, with its role and
/// label passed through to GPUI.
pub struct FocusTrap<E> {
    id: ElementId,
    focus: FocusHandle,
    modal: bool,
    land: Option<Landing>,
    base: E,
}

impl<E> FocusTrap<E> {
    /// Where the modal guard puts the keys when it moves them into this modal (a sheet's shown tab).
    pub fn on_land(mut self, land: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.land = Some(Rc::new(land));
        self
    }
}

impl<E: ParentElement> ParentElement for FocusTrap<E> {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.base.extend(elements);
    }
}

impl<E: InteractiveElement> InteractiveElement for FocusTrap<E> {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl<E: InteractiveElement> StatefulInteractiveElement for FocusTrap<E> {}

impl<E: Styled> Styled for FocusTrap<E> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl<E: Element + 'static> Element for FocusTrap<E> {
    type RequestLayoutState = E::RequestLayoutState;
    type PrepaintState = E::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn a11y_role(&self) -> Option<gpui::Role> {
        self.base.a11y_role()
    }

    fn write_a11y_info(&self, node: &mut gpui::accesskit::Node) {
        self.base.write_a11y_info(node);
    }

    fn a11y_synthetic_children(
        &mut self,
        prepaint: &mut Self::PrepaintState,
        builder: &mut gpui::A11ySubtreeBuilder,
    ) {
        self.base.a11y_synthetic_children(prepaint, builder);
    }

    fn request_layout(
        &mut self,
        global_id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        if let Some(id) = global_id {
            let traps = &mut cx.default_global::<Traps>().0;
            let entry = Entry {
                focus: self.focus.downgrade(),
                modal: self.modal,
                land: self.land.clone(),
            };
            traps.insert(id.clone(), entry);
            traps.retain(|_, e| e.focus.upgrade().is_some());
        }
        self.base.request_layout(global_id, None, window, cx)
    }

    fn prepaint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.base
            .prepaint(global_id, inspector_id, bounds, request_layout, window, cx)
    }

    fn paint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.base.paint(
            global_id,
            inspector_id,
            bounds,
            request_layout,
            prepaint,
            window,
            cx,
        )
    }
}
