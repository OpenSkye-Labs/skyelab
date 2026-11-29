//! The window's text selection, as SkyeLab's code sees it: one selection per window, made with the mouse (drag,
//! shift-click, double and triple click) and copied with Cmd-C / Ctrl-C.
//!
//! Ours draws [`SelectableText`]. Until the diff viewer and the markdown engine move here (own UI kit 8g-2, 7d-2),
//! their text still joins gpui-base's selection, so every call below acts on both, and a press that starts one clears
//! the other: the window never holds two.

mod band;
mod layer;
mod state;
mod text;

pub(crate) use layer::{DialogTexts, Layer};
pub use text::SelectableText;

use gpui::{
    App, AppContext as _, ClipboardItem, ElementId, Entity, Global, KeyBinding, ParentElement,
    WeakEntity, Window, WindowId, actions,
};
pub(crate) use state::State;
use std::collections::HashMap;

actions!(selection, [Copy]);

/// The key context `WindowRoot` gives the window, under which Cmd-C copies the selection.
pub(crate) const CONTEXT: &str = "SkyeSelection";

pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-c", Copy, Some(CONTEXT)),
        KeyBinding::new("ctrl-c", Copy, Some(CONTEXT)),
    ]);
}

#[derive(Default)]
struct Windows(HashMap<WindowId, WeakEntity<State>>);

impl Global for Windows {}

/// A new window's selection, kept by its root.
pub(crate) fn new_state(window: &Window, cx: &mut App) -> Entity<State> {
    let state = cx.new(|cx| State::new(cx));
    let windows = cx.default_global::<Windows>();
    windows.0.retain(|_, s| s.upgrade().is_some());
    windows
        .0
        .insert(window.window_handle().window_id(), state.downgrade());
    state
}

fn state_of(window: &Window, cx: &App) -> Option<Entity<State>> {
    cx.try_global::<Windows>()?
        .0
        .get(&window.window_handle().window_id())?
        .upgrade()
}

/// The focus a press on our text moves to, so Cmd-C reaches [`CONTEXT`].
pub(crate) fn focus_handle(state: &Entity<State>, cx: &App) -> gpui::FocusHandle {
    state.read(cx).focus.clone()
}

/// Clears the window's selection, on either engine.
pub fn clear(window: &mut Window, cx: &mut App) {
    if let Some(state) = state_of(window, cx)
        && state.update(cx, |s, _| s.clear())
    {
        window.refresh();
    }
    gpui_base::TextSelection::clear(window, cx);
}

#[cfg(test)]
pub fn has_selection(window: &mut Window, cx: &mut App) -> bool {
    state_of(window, cx).is_some_and(|s| s.read(cx).has_selection())
        || gpui_base::TextSelection::has_selection(window, cx)
}

/// The selected text, from whichever engine holds the selection.
pub fn selected_text(window: &mut Window, cx: &mut App) -> String {
    let ours = state_of(window, cx).map(|s| s.read(cx).selected_text());
    match ours.filter(|t| !t.is_empty()) {
        Some(text) => text,
        None => gpui_base::TextSelection::selected_text(window, cx),
    }
}

/// Our engine's selected text alone, so tests can tell the engines apart.
#[cfg(test)]
pub fn ours_selected_text(window: &mut Window, cx: &mut App) -> String {
    state_of(window, cx).map_or_else(String::new, |s| s.read(cx).selected_text())
}

/// Called from a control's mouse-down: this press starts no selection on either engine.
pub fn suppress(window: &Window, cx: &mut App) {
    if let Some(state) = state_of(window, cx) {
        state.update(cx, |s, _| s.suppressed = true);
    }
    if cx.has_global::<gpui_base::GlobalState>() {
        gpui_base::GlobalState::suppress_text_selection(cx);
    }
}

fn on_their_text(at: gpui::Point<gpui::Pixels>, window: &Window, cx: &mut App) -> bool {
    gpui_base::TextSelection::is_selectable_at(at, window, cx)
}

/// gpui-base starts a selection from any press, and its listener runs after ours: this press is ours alone.
fn take_press_from_theirs(window: &mut Window, cx: &mut App) {
    gpui_base::GlobalState::init(cx);
    gpui_base::GlobalState::suppress_text_selection(cx);
    gpui_base::TextSelection::clear(window, cx);
}

/// Cmd-C with no focused field taking it: copies the selection, trimmed, or lets the key go on when there is none.
pub(crate) fn copy(window: &mut Window, cx: &mut App) {
    let text = selected_text(window, cx).trim().to_string();
    if text.is_empty() {
        return cx.propagate();
    }
    cx.write_to_clipboard(ClipboardItem::new_string(text));
}

/// For a control that acts on the selection (the composer's Quote button).
pub trait KeepSelection: ParentElement + Sized {
    /// A press anywhere on this element neither clears the selection nor starts one, so its click still reads it.
    /// `id` must be unique among the element's children.
    fn keep_selection(self, id: impl Into<ElementId>) -> Self {
        let id = id.into();
        let ours = ElementId::Name(format!("{id}-ours").into());
        gpui_base::ElementExt::keep_text_selection(self, id).child(layer::Keep { id: ours })
    }
}

impl<T: ParentElement> KeepSelection for T {}
