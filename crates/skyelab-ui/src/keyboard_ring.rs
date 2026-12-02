//! The focus ring's rule (#238): a ring shows once a key press moves or keeps the focus, and stays until a mouse
//! press, as a browser keeps `:focus-visible`. GPUI's own `focus_visible` hides it at any mouse move while the focus
//! stays, so a keyboard user who touched the trackpad lost their place. Every ring goes through here
//! (`focus_ring_sites_test`); `WindowRoot` turns the flag on and off.

use gpui::{ParentElement, Styled, Window, WindowId};
use std::cell::RefCell;
use std::collections::HashSet;

thread_local! {
    /// The windows whose last press was a key: one UI thread, so a thread-local is the app's (and each test's own).
    static KEYBOARD: RefCell<HashSet<WindowId>> = RefCell::default();
}

/// Whether `window` shows focus rings: its last press was a key, not a mouse button. GPUI's own modality covers a
/// window without our root (a test rig), where nothing records the presses.
pub fn shown(window: &Window) -> bool {
    let id = window.window_handle().window_id();
    window.last_input_was_keyboard() || KEYBOARD.with(|k| k.borrow().contains(&id))
}

/// Records a press in `window`: a key (`true`) or a mouse button. Redraws when the rings change.
pub(crate) fn pressed(window: &mut Window, key: bool) {
    let id = window.window_handle().window_id();
    let changed = KEYBOARD.with(|k| {
        let mut k = k.borrow_mut();
        if key { k.insert(id) } else { k.remove(&id) }
    });
    if changed {
        window.refresh();
    }
}

/// `el` with its ring (`style`) while `focused` and the window shows rings.
pub fn ring<E: ParentElement + Styled>(
    el: E,
    focused: bool,
    window: &Window,
    style: impl FnOnce(E) -> E,
) -> E {
    if focused && shown(window) {
        marked(style(el))
    } else {
        el
    }
}

/// Tests find a drawn ring by the `focus-ring` selector, on an empty layer over the control (a selector of the
/// control's own would replace the one its caller set).
pub(crate) fn marked<E: ParentElement>(el: E) -> E {
    #[cfg(any(test, feature = "test-support"))]
    let el = {
        use gpui::{InteractiveElement as _, IntoElement as _, Styled as _};
        let mut el = el;
        el.extend([gpui::div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .debug_selector(|| "focus-ring".into())
            .into_any_element()]);
        el
    };
    el
}
