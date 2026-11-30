//! Content behind a modal (Settings, a dialog, a lower dialog of a stack) stays drawn, but assistive tech must not
//! reach it: GPUI answers an AXPress on any node in the tree, so Send behind Settings still "worked" (#125).
//! [`a11y_hidden`] wraps such content in one node marked hidden while `hidden` is true; AccessKit leaves a hidden node
//! and its whole subtree out of the platform tree. While false it adds no node at all.
//!
//! Deferred children (menus, dialogs, Settings itself) are drawn after the main tree, under the window's root, so a
//! wrapper never hides an overlay opened from inside it: each overlay that can sit under another wraps itself.

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Window, accesskit,
};
use std::cell::Cell;

thread_local! {
    /// How many hidden wrappers the element being prepainted sits in.
    static DEPTH: Cell<usize> = const { Cell::new(0) };
}

/// Whether the element being prepainted is inside a hidden [`a11y_hidden`] (test snapshots record it).
#[cfg(any(test, feature = "test-support"))]
pub(crate) fn inside_hidden() -> bool {
    DEPTH.with(Cell::get) > 0
}

pub struct A11yHidden {
    id: ElementId,
    child: AnyElement,
    hidden: bool,
}

/// `child`, hidden from accessibility while `hidden` (it still draws and takes the mouse as before).
pub fn a11y_hidden(id: impl Into<ElementId>, hidden: bool, child: impl IntoElement) -> A11yHidden {
    A11yHidden {
        id: id.into(),
        child: child.into_any_element(),
        hidden,
    }
}

impl Element for A11yHidden {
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
        let add = usize::from(self.hidden);
        DEPTH.with(|d| d.set(d.get() + add));
        self.child.prepaint(window, cx);
        DEPTH.with(|d| d.set(d.get() - add));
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

    fn a11y_role(&self) -> Option<accesskit::Role> {
        self.hidden.then_some(accesskit::Role::GenericContainer)
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        node.set_hidden();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_hidden_wrapper_writes_a_node_and_it_is_hidden() {
        let shown = a11y_hidden("shown", false, gpui::div());
        assert_eq!(shown.a11y_role(), None, "no node while shown");
        let hidden = a11y_hidden("hidden", true, gpui::div());
        assert_eq!(hidden.a11y_role(), Some(accesskit::Role::GenericContainer));
        let mut node = accesskit::Node::new(accesskit::Role::GenericContainer);
        hidden.write_a11y_info(&mut node);
        assert!(node.is_hidden(), "AccessKit drops a hidden node's subtree");
    }
}
