//! What `.test_support()` records: [`Observed`] wraps an element without adding a layout or accessibility node, and
//! keeps the facts of its last paint in its element state, so an element leaves [`snapshots`] once it is no longer
//! drawn and a cached view that is not redrawn keeps its entries. Nothing is cleared per frame.

use gpui::{
    App, Bounds, Element, ElementId, FocusHandle, GlobalElementId, Hitbox, InspectorElementId,
    InteractiveElement, LayoutId, Pixels, SharedString, Visibility, Window, accesskit, px,
};
use std::{
    cell::RefCell,
    collections::HashMap,
    rc::{Rc, Weak},
};

/// The facts of an observed element's last paint.
#[derive(Clone, Debug)]
pub struct ElementSnapshot {
    pub(crate) role: Option<accesskit::Role>,
    pub(crate) path: Vec<ElementId>,
    pub(crate) checked: Option<bool>,
    pub(crate) selected: Option<bool>,
    pub(crate) expanded: Option<bool>,
    pub(crate) level: Option<usize>,
    pub(crate) value: Option<SharedString>,
    pub(crate) bounds: Bounds<Pixels>,
    pub(crate) visible: bool,
    pub(crate) focused: Option<bool>,
    pub(crate) offers_focus: bool,
    pub(crate) disabled: Option<bool>,
    pub(crate) label: Option<SharedString>,
    pub(crate) description: Option<SharedString>,
    pub(crate) placeholder: Option<SharedString>,
    pub(crate) accessibility_id: Option<SharedString>,
    pub(crate) hidden: bool,
}

impl ElementSnapshot {
    pub fn role(&self) -> Option<accesskit::Role> {
        self.role
    }
    pub fn path(&self) -> &[ElementId] {
        &self.path
    }
    /// Toggled on (`Mixed` reads as `Some(false)`).
    pub fn checked(&self) -> Option<bool> {
        self.checked
    }
    pub fn selected(&self) -> Option<bool> {
        self.selected
    }
    pub fn expanded(&self) -> Option<bool> {
        self.expanded
    }
    /// The tree level (`aria_level`).
    pub fn level(&self) -> Option<usize> {
        self.level
    }
    /// The accessibility value, not the drawn text.
    pub fn value(&self) -> Option<&str> {
        self.value.as_deref()
    }
    pub fn bounds(&self) -> Bounds<Pixels> {
        self.bounds
    }
    /// Drawn with some area inside the window and its clip, not hidden and not fully transparent.
    pub fn visible(&self) -> bool {
        self.visible
    }
    /// Whether the handle passed to `track_focus` after `.test_support()` holds the focus. Panics when the node
    /// offers focus but that binding was not seen (`track_focus` came first).
    pub fn focused(&self) -> Option<bool> {
        assert!(
            self.focused.is_some() || !self.offers_focus,
            "focus binding was not observed for {:?}; call .test_support() before .track_focus(&handle)",
            self.path
        );
        self.focused
    }
    /// `Some(true)` when the node is disabled, else `None`.
    pub fn disabled(&self) -> Option<bool> {
        self.disabled
    }
    /// Its stable automation id (`accessibility_id`, macOS's AXIdentifier).
    pub fn accessibility_id(&self) -> Option<&str> {
        self.accessibility_id.as_deref()
    }
    /// Whether it sits inside a hidden [`crate::a11y_hidden`], so assistive tech can't reach it (behind a modal).
    pub fn hidden(&self) -> bool {
        self.hidden
    }
    pub fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }
    pub fn placeholder(&self) -> Option<&str> {
        self.placeholder.as_deref()
    }
}

// Each window owns its own text system, so its address tells windows (and apps) apart; entries never own a window.
type WindowKey = usize;
type Registry = HashMap<WindowKey, HashMap<GlobalElementId, Weak<Registration>>>;
thread_local! { static REGISTRY: RefCell<Registry> = RefCell::new(HashMap::new()); }

fn window_key(window: &Window) -> WindowKey {
    Rc::as_ptr(window.text_system()) as usize
}

/// One observed element's entry, owned by its element state.
pub struct Registration {
    window: WindowKey,
    global_id: GlobalElementId,
    facts: RefCell<ElementSnapshot>,
}

impl Drop for Registration {
    fn drop(&mut self) {
        let _ = REGISTRY.try_with(|registry| {
            if let Ok(mut registry) = registry.try_borrow_mut()
                && let Some(entries) = registry.get_mut(&self.window)
            {
                let replaced = entries
                    .get(&self.global_id)
                    .is_some_and(|w| w.strong_count() > 0);
                if !replaced {
                    entries.remove(&self.global_id);
                }
                if entries.is_empty() {
                    registry.remove(&self.window);
                }
            }
        });
    }
}

/// Every element observed in `window`'s drawn frames that is still drawn, in no particular order.
pub fn snapshots(window: &Window) -> Vec<ElementSnapshot> {
    REGISTRY.with(|registry| {
        registry
            .borrow()
            .get(&window_key(window))
            .map(|entries| {
                entries
                    .values()
                    .filter_map(Weak::upgrade)
                    .map(|entry| entry.facts.borrow().clone())
                    .collect()
            })
            .unwrap_or_default()
    })
}

/// The innermost observed element holding the focus. `focused` is true on every observed ancestor of the focus too (a
/// named region's root), so the first focused node found can be one of them.
pub fn focused_node(window: &Window) -> Option<ElementSnapshot> {
    snapshots(window)
        .into_iter()
        .filter(|s| s.focused == Some(true))
        .max_by_key(|s| s.path.len())
}

/// The one drawn element below `scope` whose id is `id`. Panics when more than one matches.
pub fn find(window: &Window, scope: &[ElementId], id: &ElementId) -> Option<ElementSnapshot> {
    let mut found: Vec<_> = snapshots(window)
        .into_iter()
        .filter(|s| {
            s.path.len() > scope.len() && s.path.starts_with(scope) && s.path.last() == Some(id)
        })
        .collect();
    assert!(
        found.len() <= 1,
        "ambiguous ElementId {id:?}: {:?}",
        found.iter().map(|s| &s.path).collect::<Vec<_>>()
    );
    found.pop()
}

/// An element registered for [`snapshots`]; it forwards everything to the element it wraps.
pub struct Observed<E> {
    inner: E,
    focus: Option<FocusHandle>,
}

impl<E: Element> Observed<E> {
    pub(crate) fn new(inner: E) -> Self {
        assert!(
            Element::id(&inner).is_some(),
            "test_support needs an element with an id"
        );
        Self { inner, focus: None }
    }

    /// Registering again keeps the one registration.
    pub fn test_support(self) -> Self {
        self
    }
}

impl<E: Element<PrepaintState = Option<Hitbox>> + InteractiveElement> Element for Observed<E> {
    type RequestLayoutState = E::RequestLayoutState;
    type PrepaintState = (Option<Hitbox>, Rc<Registration>);

    fn id(&self) -> Option<ElementId> {
        Element::id(&self.inner)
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
        let global_id = id.expect("an observed element has an id (checked in new)");
        let role = self.inner.a11y_role();
        let mut node = accesskit::Node::new(role.unwrap_or(accesskit::Role::Unknown));
        self.inner.write_a11y_info(&mut node);
        let own = |s: Option<&str>| s.map(|s| SharedString::from(s.to_owned()));
        let facts = ElementSnapshot {
            role,
            path: global_id.to_vec(),
            checked: node.toggled().map(|t| t == accesskit::Toggled::True),
            selected: node.is_selected(),
            expanded: node.is_expanded(),
            level: node.level(),
            value: own(node.value()),
            bounds,
            visible: false,
            focused: None,
            offers_focus: node.supports_action(accesskit::Action::Focus),
            disabled: node.is_disabled().then_some(true),
            label: own(node.label()),
            description: own(node.description()),
            placeholder: own(node.placeholder()),
            accessibility_id: own(node.author_id()),
            hidden: crate::a11y_hidden::inside_hidden(),
        };
        let registration =
            window.with_element_state(global_id, |state: Option<Rc<Registration>>, window| {
                let registration = state.unwrap_or_else(|| {
                    Rc::new(Registration {
                        window: window_key(window),
                        global_id: global_id.clone(),
                        facts: RefCell::new(facts.clone()),
                    })
                });
                *registration.facts.borrow_mut() = facts;
                REGISTRY.with(|registry| {
                    registry
                        .borrow_mut()
                        .entry(registration.window)
                        .or_default()
                        .insert(global_id.clone(), Rc::downgrade(&registration));
                });
                (registration.clone(), registration)
            });
        let hitbox = self
            .inner
            .prepaint(id, inspector, bounds, layout, window, cx);
        (hitbox, registration)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        paint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let style = self
            .inner
            .interactivity()
            .compute_style(id, paint.0.as_ref(), window, cx);
        let clipped = bounds
            .intersect(&window.content_mask().bounds)
            .intersect(&Bounds::new(Default::default(), window.viewport_size()));
        {
            let mut facts = paint.1.facts.borrow_mut();
            facts.visible = style.visibility != Visibility::Hidden
                && style.opacity.unwrap_or(1.) > 0.
                && clipped.size.width > px(0.)
                && clipped.size.height > px(0.);
            facts.focused = self
                .focus
                .as_ref()
                .map(|focus| focus.contains_focused(window, cx));
        }
        self.inner
            .paint(id, inspector, bounds, layout, &mut paint.0, window, cx);
    }

    fn a11y_role(&self) -> Option<accesskit::Role> {
        self.inner.a11y_role()
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        self.inner.write_a11y_info(node);
    }

    fn a11y_synthetic_children(
        &mut self,
        paint: &mut Self::PrepaintState,
        builder: &mut gpui::A11ySubtreeBuilder,
    ) {
        self.inner.a11y_synthetic_children(&mut paint.0, builder);
    }
}

impl<E: Element<PrepaintState = Option<Hitbox>> + InteractiveElement + gpui::Styled> gpui::Styled
    for Observed<E>
{
    fn style(&mut self) -> &mut gpui::StyleRefinement {
        self.inner.style()
    }
}

impl<E: Element<PrepaintState = Option<Hitbox>> + InteractiveElement> InteractiveElement
    for Observed<E>
{
    fn interactivity(&mut self) -> &mut gpui::Interactivity {
        self.inner.interactivity()
    }

    fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self.inner = self.inner.track_focus(focus);
        self
    }
}

impl<E: Element<PrepaintState = Option<Hitbox>> + InteractiveElement + gpui::ParentElement>
    gpui::ParentElement for Observed<E>
{
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui::AnyElement>) {
        self.inner.extend(elements);
    }
}

impl<E: Element<PrepaintState = Option<Hitbox>> + gpui::StatefulInteractiveElement>
    gpui::StatefulInteractiveElement for Observed<E>
{
}
