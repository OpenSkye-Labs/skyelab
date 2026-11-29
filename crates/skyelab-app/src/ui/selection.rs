//! The window's text selection, as SkyeLab's code sees it: one selection per window, made with the mouse (drag,
//! shift-click, double and triple click) and copied with Cmd-C / Ctrl-C.
//!
//! It holds [`SelectableText`], agent replies' markdown ([`register`]) and the diff viewer's virtualized rows
//! ([`register_keyed`]).

mod band;
mod layer;
mod scroll;
mod state;
mod text;

pub(crate) use layer::{DialogTexts, Layer};
pub use text::SelectableText;

use gpui::{
    App, AppContext as _, ClipboardItem, ElementId, Entity, Global, InteractiveElement as _,
    IntoElement, KeyBinding, ParentElement, Styled as _, WeakEntity, Window, WindowId, actions,
};
pub(crate) use state::State;
pub use state::{CopyFn, Keyed, Picked, Run};
use std::collections::HashMap;

actions!(selection, [Copy]);

pub(crate) const CONTEXT: &str = "SkyeSelection";

pub(crate) fn bind_keys(cx: &mut App) {
    // ctrl-c on macOS is a terminal's interrupt, never Copy (gpui-base splits it the same way).
    let key = if cfg!(target_os = "macos") {
        "cmd-c"
    } else {
        "ctrl-c"
    };
    cx.bind_keys([KeyBinding::new(key, Copy, Some(CONTEXT))]);
}

#[derive(Default)]
struct Windows(HashMap<WindowId, WeakEntity<State>>);

impl Global for Windows {}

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

/// Where Cmd-C is dispatched from after a press on our text when nothing else in the window has the focus: with no
/// focus, keys reach only the window's outermost node, outside [`CONTEXT`].
pub(crate) fn focus_target(state: &Entity<State>, cx: &App) -> impl IntoElement {
    gpui::div()
        .absolute()
        .size_0()
        .track_focus(&state.read(cx).focus)
}

/// Joins text of many runs (a markdown reply) to the window's selection as one item, for this frame: call it from the
/// element's prepaint, after its runs laid out. `copy` turns the runs' selected ranges into the copied text.
pub fn register(
    key: &gpui::GlobalElementId,
    bounds: gpui::Bounds<gpui::Pixels>,
    hitbox: gpui::Hitbox,
    runs: Vec<Run>,
    copy: CopyFn,
    window: &mut Window,
    cx: &mut App,
) {
    let drawn = drawn_marker(key, window);
    if let Some(state) = state_of(window, cx) {
        state.update(cx, |s, _| {
            s.push(key.clone(), bounds, hitbox, runs, (Some(copy), None), drawn)
        });
    }
}

/// Joins text addressed by content keys (virtualized rows) to the window's selection as one item, for this frame:
/// `runs` are the rows drawn now (double and triple click read them), `keyed` resolves points and copies from keys.
pub fn register_keyed(
    key: &gpui::GlobalElementId,
    bounds: gpui::Bounds<gpui::Pixels>,
    hitbox: gpui::Hitbox,
    runs: Vec<Run>,
    keyed: Keyed,
    window: &mut Window,
    cx: &mut App,
) {
    let drawn = drawn_marker(key, window);
    if let Some(state) = state_of(window, cx) {
        state.update(cx, |s, _| {
            s.push(
                key.clone(),
                bounds,
                hitbox,
                runs,
                (None, Some(keyed)),
                drawn,
            )
        });
    }
}

/// The selection's two content keys in the keyed item `key`, in reading order.
pub fn keys_of(key: &gpui::GlobalElementId, window: &Window, cx: &App) -> Option<(u64, u64)> {
    state_of(window, cx)?.read(cx).keys_of(key)
}

/// Selects from `keys.0` to `keys.1` in the keyed item `key` (select-all).
pub fn select_keys(
    key: &gpui::GlobalElementId,
    keys: (u64, u64),
    window: &mut Window,
    cx: &mut App,
) {
    if let Some(state) = state_of(window, cx) {
        state.update(cx, |s, _| s.select_keys(key, keys));
        window.refresh();
    }
}

/// A token kept in `key`'s element state: GPUI keeps it through frames that reuse the element's view and drops it
/// once the element isn't drawn, which is how the selection tells a reused text from a departed one.
pub(crate) fn drawn_marker(key: &gpui::GlobalElementId, window: &mut Window) -> std::rc::Weak<()> {
    window.with_element_state(key, |token: Option<std::rc::Rc<()>>, _| {
        let token = token.unwrap_or_default();
        (std::rc::Rc::downgrade(&token), token)
    })
}

/// The selected range of the `run`th run `key` registered this frame.
pub fn range_of_run(
    key: &gpui::GlobalElementId,
    run: usize,
    window: &Window,
    cx: &App,
) -> Option<std::ops::Range<usize>> {
    state_of(window, cx)?.read(cx).range_of(key, run)
}

/// The selection's two ends as the item `key` registered this frame reads them.
pub fn band_of(
    key: &gpui::GlobalElementId,
    window: &Window,
    cx: &App,
) -> Option<(gpui::Point<gpui::Pixels>, gpui::Point<gpui::Pixels>)> {
    state_of(window, cx)?.read(cx).band_of(key)
}

/// Whether a block drawn at `bounds` with no text of its own (a diagram) is selected whole by `band`, as gpui-base
/// selects a custom block: the band crosses it, not only within it.
pub fn covers_block(
    bounds: gpui::Bounds<gpui::Pixels>,
    (start, end): (gpui::Point<gpui::Pixels>, gpui::Point<gpui::Pixels>),
) -> bool {
    let (a, b) = (bounds.contains(&start), bounds.contains(&end));
    start != end
        && !(a && b)
        && (a
            || b
            || band::in_band(
                bounds.origin,
                bounds.size.width,
                start,
                end,
                bounds.size.height,
            ))
}

/// Whether `band` reaches the rows of a block drawn at `bounds`.
pub fn reaches(
    bounds: gpui::Bounds<gpui::Pixels>,
    (start, end): (gpui::Point<gpui::Pixels>, gpui::Point<gpui::Pixels>),
) -> bool {
    bounds.size.height > gpui::Pixels::ZERO
        && bounds.bottom() > start.y.min(end.y)
        && bounds.top() <= start.y.max(end.y)
}

/// Clears the window's selection.
pub fn clear(window: &mut Window, cx: &mut App) {
    if let Some(state) = state_of(window, cx)
        && state.update(cx, |s, _| s.clear())
    {
        window.refresh();
    }
}

#[cfg(test)]
pub fn has_selection(window: &mut Window, cx: &mut App) -> bool {
    state_of(window, cx).is_some_and(|s| s.read(cx).has_selection())
}

/// The selected text.
pub fn selected_text(window: &mut Window, cx: &mut App) -> String {
    state_of(window, cx).map_or_else(String::new, |s| s.read(cx).selected_text(cx))
}

#[cfg(test)]
pub fn ours_selected_text(window: &mut Window, cx: &mut App) -> String {
    selected_text(window, cx)
}

/// Called from a control's mouse-down: this press starts no selection.
pub fn suppress(window: &Window, cx: &mut App) {
    if let Some(state) = state_of(window, cx) {
        state.update(cx, |s, _| s.suppressed = true);
    }
}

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
        self.child(layer::Keep { id: id.into() })
    }
}

impl<T: ParentElement> KeepSelection for T {}
