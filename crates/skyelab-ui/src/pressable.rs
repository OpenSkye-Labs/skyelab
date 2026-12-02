//! SkyeLab's headless button: what makes a styled control press like a button, with no look of its own. Under
//! [`super::Button`], `Switch`/`Checkbox`, `SegmentedControl`/`Tabs` items and the Appearance cards.
//!
//! It owns: the role (Button unless given), the accessible name, a focus handle (keyed under its id, or the caller's
//! via [`Pressable::track_focus`]) that is a tab stop while enabled, Enter/Space and the a11y Click through GPUI's own
//! `on_click` (keyboard clicks fire on key-up), and while disabled: no click, a left press that stops at it, no hover
//! or active style, and an a11y node marked disabled. A disabled button that holds focus keeps tracking it until focus
//! moves, so Tab and Shift-Tab still leave it both ways. The caller's style goes on last, over our centering and the
//! one-line line height, so it wins.

use crate::TestSupportExt as _;
use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, FocusHandle, InteractiveElement, Interactivity,
    IntoElement, MouseButton, ParentElement, Refineable as _, RenderOnce, Role, SharedString,
    Stateful, StatefulInteractiveElement, StyleRefinement, Styled, Window, div, prelude::*,
    relative,
};
use std::rc::Rc;

type OnClick = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Pressable {
    id: ElementId,
    base: Stateful<Div>,
    /// The caller's style, kept apart so it refines over ours at render.
    style: StyleRefinement,
    hover: Option<StyleRefinement>,
    active: Option<StyleRefinement>,
    ring: Option<StyleRefinement>,
    children: Vec<AnyElement>,
    disabled: bool,
    tab_stop: bool,
    role: Option<Role>,
    label: Option<SharedString>,
    focus: Option<FocusHandle>,
    on_click: Option<OnClick>,
}

impl Pressable {
    pub fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            base: div().id(id.clone()),
            id,
            style: StyleRefinement::default(),
            hover: None,
            active: None,
            ring: None,
            children: Vec::new(),
            disabled: false,
            tab_stop: true,
            role: None,
            label: None,
            focus: None,
            on_click: None,
        }
    }

    /// Ignores pointer and keyboard activation and leaves the Tab order (focus it holds stays until it moves).
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether Tab stops on it (on by default).
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }

    /// The accessibility role, Button by default.
    pub fn role(mut self, role: Role) -> Self {
        self.role = Some(role);
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The focus ring's style, drawn by `keyboard_ring`'s rule: from a key press until a mouse press.
    pub fn keyboard_ring(mut self, f: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.ring = Some(f(StyleRefinement::default()));
        self
    }

    /// Tracks the caller's focus handle instead of one keyed under its id.
    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }

    /// Runs on a left click, Enter or Space (on key-up), and an accessibility press; never while disabled.
    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

#[cfg(any(test, feature = "test-support"))]
impl Pressable {
    /// The role and the accessibility node it will draw with, before it is drawn (the focused-stop record).
    pub(crate) fn a11y_facts(&self) -> (gpui::accesskit::Role, gpui::accesskit::Node) {
        use gpui::Element as _;
        let role = self.role.or(self.base.a11y_role()).unwrap_or(Role::Button);
        let mut node = gpui::accesskit::Node::new(role);
        self.base.write_a11y_info(&mut node);
        if let Some(label) = &self.label {
            node.set_label(label.to_string());
        }
        (role, node)
    }
}

impl Styled for Pressable {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Pressable {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl InteractiveElement for Pressable {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }

    // Kept apart so a disabled button draws none (GPUI would apply it straight away).
    fn hover(mut self, f: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.hover = Some(f(StyleRefinement::default()));
        self
    }
}

impl StatefulInteractiveElement for Pressable {
    fn active(mut self, f: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.active = Some(f(StyleRefinement::default()));
        self
    }
}

impl RenderOnce for Pressable {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = self.focus.unwrap_or_else(|| {
            window
                .use_keyed_state(self.id, cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone()
        });
        let disabled = self.disabled;
        let pointer = move |s: StyleRefinement| {
            if disabled {
                StyleRefinement::default()
            } else {
                s
            }
        };
        let mut el = self
            .base
            .flex()
            .items_center()
            .justify_center()
            // The text box exactly the font size, so the caller's height and padding size the control.
            .line_height(relative(1.))
            .role(self.role.unwrap_or(Role::Button))
            .when_some(self.label, |el, l| el.aria_label(l))
            .when(disabled, |el| {
                el.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            })
            .when_some(self.on_click.filter(|_| !disabled), |el, f| {
                el.on_click(move |e, window, cx| f(e, window, cx))
            })
            // GPUI arms a keyboard click on any Return/Space down, auto-repeat included: a control that got the focus
            // while the key that moved it there is still held (Sharing's switch, #235) would act on its release.
            .capture_key_down(|e, window, _| {
                if e.is_held && matches!(e.keystroke.key.as_str(), "enter" | "space") {
                    window.prevent_default();
                }
            })
            .when_some(self.hover, |el, s| el.hover(|_| pointer(s)))
            .when_some(self.active, |el, s| el.active(|_| pointer(s)))
            .children(self.children);
        el.style().refine(&self.style);
        let ringed = focus.is_focused(window) && super::keyboard_ring::shown(window);
        if let Some(ring) = self.ring.filter(|_| ringed) {
            el.style().refine(&ring);
            el = super::keyboard_ring::marked(el);
        }
        // Registered for test snapshots (the old kit's until 8b) around the disabled mark, so the snapshot sees it.
        super::a11y_disabled::a11y_disabled(el, disabled)
            .test_support()
            .when(!disabled || focus.is_focused(window), |el| {
                el.track_focus(&focus.tab_index(0).tab_stop(self.tab_stop && !disabled))
            })
    }
}
