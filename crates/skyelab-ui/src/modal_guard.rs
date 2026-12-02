//! No key reaches anything under an open modal layer (#230). The layers are the top dialog, else every drawn
//! [`crate::FocusTrapExt::modal_trap`] (the tools sheet, Settings). A key pressed while the focus sits outside them (a
//! late focus call put it on the page underneath, or it was left there when the layer opened) moves the focus into the
//! layer and is swallowed, so typed text, Return or a paste never edit or send a draft nobody can see. Navigation keys
//! and Esc run again from inside the layer ([`replays`]).

use crate::dialog_layer::DialogLayer;
use crate::focus_trap::{self, Landing};
use gpui::{App, FocusHandle, Keystroke, Subscription, Window};

/// The modal layer the focus is outside of, if one is open in `window`, with where its keys land.
pub fn modal_outside(window: &Window, cx: &App) -> Option<(FocusHandle, Option<Landing>)> {
    if let Some(top) = DialogLayer::of(window, cx).and_then(|d| d.read(cx).top_focus()) {
        return (!top.contains_focused(window, cx)).then_some((top, None));
    }
    let modals = focus_trap::drawn_modals(window, cx);
    if modals.iter().any(|(m, _)| m.contains_focused(window, cx)) {
        return None;
    }
    modals.into_iter().next()
}

/// Moves the focus into `layer`: where it says its keys land, else its first stop, else its own handle.
fn land_in(layer: &FocusHandle, land: Option<Landing>, window: &mut Window, cx: &mut App) {
    layer.focus(window, cx);
    match land {
        Some(land) => land(window, cx),
        None => {
            window.focus_next(cx);
            focus_trap::stay_inside(layer, window, cx, Window::focus_next);
        }
    }
}

/// Installs the guard on `window`: a keystroke interceptor that runs before any key binding or text input.
pub(crate) fn install(window: &Window, cx: &mut App) -> Subscription {
    let here = window.window_handle();
    cx.intercept_keystrokes(move |event, window, cx| {
        if window.window_handle() != here || event.keystroke.is_modifier_key() {
            return;
        }
        let Some((layer, land)) = modal_outside(window, cx) else {
            return;
        };
        land_in(&layer, land, window, cx);
        cx.stop_propagation();
        if replays(&event.keystroke) {
            let key = event.keystroke.clone();
            window.defer(cx, move |window, cx| {
                window.dispatch_keystroke(key, cx);
            });
        }
    })
}

/// Whether a key that only moved the focus somewhere it wasn't aimed runs again from there: navigation keys and ⌘/⌃
/// chords that don't send or edit text. Return, Space, typed text and ⌥ alone (it types on macOS: ⌥A is "å") only
/// move the focus: a key aimed at one control must never type into or press another.
pub fn replays(key: &Keystroke) -> bool {
    let m = &key.modifiers;
    let k = key.key.as_str();
    let edits = matches!(
        k,
        "enter" | "space" | "backspace" | "delete" | "x" | "v" | "z"
    );
    ((m.platform || m.control) && !edits)
        || matches!(
            k,
            "escape" | "up" | "down" | "left" | "right" | "home" | "end" | "pageup" | "pagedown"
        )
        || k.strip_prefix('f').is_some_and(|n| n.parse::<u8>().is_ok())
}
