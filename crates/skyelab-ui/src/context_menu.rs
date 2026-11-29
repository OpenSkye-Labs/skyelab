//! A right-click menu on any element: [`ContextMenuExt::context_menu`] opens a [`PopupMenu`] at the pointer. The
//! element keeps its own layout; the menu draws in a deferred layer at the popup priority.

use super::PopupMenu;
use super::menu::POPUP_PRIORITY;
use gpui::{
    AnyElement, App, Bounds, Context, DismissEvent, Element, ElementId, Entity, Focusable as _,
    GlobalElementId, Hitbox, HitboxBehavior, InspectorElementId, InteractiveElement, IntoElement,
    LayoutId, MouseButton, MouseDownEvent, ParentElement, Pixels, Point, StyleRefinement, Styled,
    Subscription, Window, anchored, deferred, div, px,
};
use std::{cell::RefCell, rc::Rc};

type Build = dyn Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu;

pub trait ContextMenuExt: InteractiveElement + ParentElement + Styled + Sized {
    /// Opens the menu `build` fills at the pointer on a right press inside this element. A child that stops the
    /// press's propagation (a terminal handing the click to its program) keeps it. The menu is built each time.
    #[track_caller]
    fn context_menu(
        mut self,
        build: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
    ) -> ContextMenu<Self> {
        let caller = std::panic::Location::caller();
        let id = self.interactivity().element_id.clone().map_or_else(
            || ElementId::CodeLocation(*caller),
            |id| ElementId::Name(format!("context-menu-{id:?}").into()),
        );
        ContextMenu {
            id,
            element: Some(self),
            build: Rc::new(build),
            unused_style: StyleRefinement::default(),
        }
    }
}

impl<E: InteractiveElement + ParentElement + Styled> ContextMenuExt for E {}

pub struct ContextMenu<E> {
    id: ElementId,
    element: Option<E>,
    build: Rc<Build>,
    unused_style: StyleRefinement,
}

#[derive(Default)]
struct Open {
    menu: Option<(Point<Pixels>, Entity<PopupMenu>)>,
    _dismiss: Option<Subscription>,
}

#[derive(Default)]
pub struct ContextMenuState {
    element: Option<AnyElement>,
    open: Rc<RefCell<Open>>,
}

impl<E: ParentElement + Styled> ParentElement for ContextMenu<E> {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        if let Some(element) = &mut self.element {
            element.extend(elements);
        }
    }
}

impl<E: ParentElement + Styled> Styled for ContextMenu<E> {
    fn style(&mut self) -> &mut StyleRefinement {
        match &mut self.element {
            Some(element) => element.style(),
            None => &mut self.unused_style,
        }
    }
}

/// The open menu over the whole window, so the page under it doesn't scroll, at `at` and kept inside the window.
fn layer(at: Point<Pixels>, menu: Entity<PopupMenu>, window: &Window) -> AnyElement {
    let size = window.bounds().size;
    deferred(
        anchored().child(
            div()
                .w(size.width)
                .h(size.height)
                .on_scroll(|_, _, cx| cx.stop_propagation())
                .child(
                    anchored()
                        .position(at)
                        .snap_to_window_with_margin(px(8.))
                        .child(menu),
                ),
        ),
    )
    .with_priority(POPUP_PRIORITY)
    .into_any_element()
}

impl<E: ParentElement + Styled + IntoElement + 'static> Element for ContextMenu<E> {
    type RequestLayoutState = ContextMenuState;
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        window.with_optional_element_state::<Rc<RefCell<Open>>, _>(id, |state, window| {
            let open = state.flatten().unwrap_or_default();
            let menu = open.borrow().menu.clone();
            let element = self
                .element
                .take()
                .expect("an element lays out once a frame");
            let mut element = match menu {
                Some((at, menu)) => element.child(layer(at, menu, window)).into_any_element(),
                None => element.into_any_element(),
            };
            let layout = element.request_layout(window, cx);
            let state = ContextMenuState {
                element: Some(element),
                open: open.clone(),
            };
            ((layout, state), Some(open))
        })
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        if let Some(element) = &mut state.element {
            element.prepaint(window, cx);
        }
        window.insert_hitbox(bounds, HitboxBehavior::Normal)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        state: &mut Self::RequestLayoutState,
        hitbox: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        // Before the children paint, so the bubble phase reaches them first.
        let (open, build, hitbox) = (state.open.clone(), self.build.clone(), hitbox.clone());
        window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
            if phase.bubble() && e.button == MouseButton::Right && hitbox.is_hovered(window) {
                cx.stop_propagation();
                open_at(&open, &build, e.position, window, cx);
            }
        });
        if let Some(element) = &mut state.element {
            element.paint(window, cx);
        }
    }
}

fn open_at(
    open: &Rc<RefCell<Open>>,
    build: &Rc<Build>,
    at: Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let (open, build) = (open.clone(), build.clone());
    // After the press is dispatched: whatever it focuses is what the menu gives focus back to.
    window.defer(cx, move |window, cx| {
        let menu = PopupMenu::build(window, cx, move |m, window, cx| build(m, window, cx));
        menu.focus_handle(cx).focus(window, cx);
        let weak = Rc::downgrade(&open);
        let dismissed = menu.downgrade();
        let dismiss = window.subscribe(&menu, cx, move |_, _: &DismissEvent, window, _| {
            let Some(open) = weak.upgrade() else { return };
            let mut open = open.borrow_mut();
            // An older menu closing (the press that opened this one landed outside it) leaves this one open.
            if open
                .menu
                .as_ref()
                .is_some_and(|(_, m)| m.downgrade() == dismissed)
            {
                *open = Open::default();
                window.refresh();
            }
        });
        *open.borrow_mut() = Open {
            menu: Some((at, menu)),
            _dismiss: Some(dismiss),
        };
        window.refresh();
    });
}
