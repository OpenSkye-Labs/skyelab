//! Test builds: the kit control holding each window's focus, as it was last drawn (docs/gpui/keyboard.md, "Focus
//! model", rule 1). Every kit stop reports through `focus_scroll::track_focused`; a focus on anything else has no
//! record, which is how a test tells a nameless stop from a kit control.

use gpui::{App, Bounds, Pixels, WeakFocusHandle, Window, WindowId, accesskit};
use std::cell::RefCell;

/// The focused kit control: its role, its name, where it was drawn and the clip it was drawn in.
#[derive(Clone, Debug)]
pub struct FocusedStop {
    pub role: accesskit::Role,
    pub name: String,
    pub bounds: Bounds<Pixels>,
    pub clip: Bounds<Pixels>,
}

thread_local! {
    /// Per window, the last focused kit control drawn. Kept across frames: a cached view replays its paint without
    /// prepainting, so a control drawn earlier and unchanged since still holds the focus.
    static STOPS: RefCell<Vec<(WindowId, WeakFocusHandle, FocusedStop)>> = const { RefCell::new(Vec::new()) };
}

/// Called by a kit control drawn with the focus.
pub(crate) fn record(
    role: Option<accesskit::Role>,
    node: &accesskit::Node,
    bounds: Bounds<Pixels>,
    window: &Window,
    cx: &App,
) {
    let Some(focused) = window.focused(cx) else {
        return;
    };
    let id = window.window_handle().window_id();
    let stop = FocusedStop {
        role: role.unwrap_or(accesskit::Role::Unknown),
        name: node.label().unwrap_or_default().to_owned(),
        bounds,
        clip: window.content_mask().bounds,
    };
    STOPS.with_borrow_mut(|stops| {
        stops.retain(|(w, h, _)| *w != id && h.upgrade().is_some());
        stops.push((id, focused.downgrade(), stop));
    });
}

/// The kit control holding the focus in `window`, if the focus is on one drawn in the last frame.
pub fn focused_stop(window: &Window, cx: &App) -> Option<FocusedStop> {
    let focused = window.focused(cx)?;
    if !focused.is_rendered(window) {
        return None;
    }
    let id = window.window_handle().window_id();
    STOPS.with_borrow(|stops| {
        stops
            .iter()
            .find(|(w, h, _)| *w == id && h.upgrade().as_ref() == Some(&focused))
            .map(|(_, _, s)| s.clone())
    })
}
