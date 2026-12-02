//! A row of tabs with the ARIA tabs keyboard (manual activation): the list is one tab stop, entered on the selected
//! tab; Left/Right move the focus between tabs and wrap, Home/End reach the ends; Enter and Space click the focused
//! tab (GPUI's keyboard click). Moving the focus never selects: what a click does stays with the caller.

use crate::{ObservedElement, TestSupportExt as _};
use gpui::{
    App, Div, ElementId, FocusHandle, InteractiveElement as _, KeyDownEvent, MouseButton,
    SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, Window, accesskit, div,
    relative,
};
use std::rc::Rc;

/// One frame's tab list: each tab's focus handle, kept across frames, and which tab is the list's one tab stop.
pub struct TabList {
    handles: Rc<[FocusHandle]>,
    selected: Option<usize>,
    stop: usize,
}

impl TabList {
    /// `id` keeps the tabs' focus handles across frames, so it must be unique to this list.
    pub fn new(
        id: impl Into<ElementId>,
        len: usize,
        selected: Option<usize>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let state = window.use_keyed_state(id.into(), cx, |_, _| Vec::<FocusHandle>::new());
        // A tab that goes away takes its handle (and any focus on it) along, as an unrendered tab's state would.
        if state.read(cx).len() != len {
            state.update(cx, |handles, cx| {
                handles.resize_with(len, || cx.focus_handle());
            });
        }
        let handles: Rc<[FocusHandle]> = state.read(cx)[..].into();
        // The stop is re-picked each frame; a focus move refreshes the window, so the next frame sees it.
        let stop = handles
            .iter()
            .position(|h| h.is_focused(window))
            .or(selected.filter(|&ix| ix < len))
            .unwrap_or(0);
        Self {
            handles,
            selected,
            stop,
        }
    }

    /// Tab `ix`'s focus handle.
    pub fn handle(&self, ix: usize) -> Option<FocusHandle> {
        self.handles.get(ix).cloned()
    }

    /// The list's root: role `TabList`, and the arrow, Home and End keys while a tab has the focus.
    pub fn root(&self, base: Stateful<Div>) -> ObservedElement<Stateful<Div>> {
        let handles = self.handles.clone();
        base.test_support()
            .role(accesskit::Role::TabList)
            .aria_orientation(accesskit::Orientation::Horizontal)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if let Some(target) = arrow_target(&handles, event, window) {
                    window.focus(&handles[target], cx);
                    cx.stop_propagation();
                }
            })
    }

    /// Tab `ix`, named `label`: role `Tab`, focusable, and a press that takes the focus and goes no further.
    /// Styles set on it after this call win over its centered defaults.
    /// Whether tab `ix` holds the focus (its ring is drawn by `keyboard_ring::ring`).
    pub fn is_focused(&self, ix: usize, window: &gpui::Window) -> bool {
        self.handles.get(ix).is_some_and(|h| h.is_focused(window))
    }

    pub fn tab(&self, ix: usize, label: impl Into<SharedString>) -> ObservedElement<Stateful<Div>> {
        let handle = self.handles[ix].clone().tab_stop(ix == self.stop);
        let pressed = handle.clone();
        div()
            .id(ix)
            .test_support()
            .track_focus(&handle)
            .role(accesskit::Role::Tab)
            .flex()
            .items_center()
            .justify_center()
            .line_height(relative(1.))
            .aria_label(label.into())
            .aria_selected(self.selected == Some(ix))
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                // A control inside the tab may already have taken the press's focus.
                if !window.default_prevented() {
                    window.focus(&pressed, cx);
                    window.prevent_default();
                }
                cx.stop_propagation();
            })
    }
}

fn arrow_target(handles: &[FocusHandle], event: &KeyDownEvent, window: &Window) -> Option<usize> {
    if event.keystroke.modifiers.modified() {
        return None;
    }
    let current = handles.iter().position(|h| h.is_focused(window))?;
    let last = handles.len().checked_sub(1)?;
    Some(match event.keystroke.key.as_str() {
        "left" if current == 0 => last,
        "left" => current - 1,
        "right" if current == last => 0,
        "right" => current + 1,
        "home" => 0,
        "end" => last,
        _ => return None,
    })
}
