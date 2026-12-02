//! Rule 4 of the focus model (docs/gpui/keyboard.md): when the focused element goes away (an answered card's
//! buttons, a closed panel's tab) and nothing has the focus, it lands by one rule. In the thread that held it: its
//! waiting card's Deny, else its prompt. Else the floating tools panel's shown control, then the shown thread's
//! prompt, then the window. A focus that moved somewhere (a terminal, a browser) is never taken.
//!
//! The keys never go dead (#225). GPUI fires focus-lost only when a frame with a focus path is followed by one
//! without; a handle focused while not drawn (here, or anywhere) leaves no path and no further focus-lost, and every
//! key then starts above the workspace's key context. So a key pressed while the focus isn't drawn lands it first,
//! and a landing checks once its frame has drawn that its target was.

use super::Workspace;
use crate::ui::dock::DockPlacement;
use gpui::{Context, Focusable as _, Window};

impl Workspace {
    pub(in crate::workspace) fn land_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A background window's focus is the user's to come back to, and a dialog keeps its own.
        if !window.is_window_active() || crate::ui::has_active_dialog(window, cx) {
            return;
        }
        let lost = window.focus_lost_restore_target(cx);
        let threads: Vec<_> = self
            .side_chats
            .iter()
            .map(|s| s.read(cx).view.clone())
            .chain(self.current_thread())
            .collect();
        let owner = lost.as_ref().and_then(|lost| {
            threads
                .iter()
                .find(|v| v.focus_handle(cx).contains(lost, window))
                .cloned()
        });
        if owner.is_none() && self.focus_sheet(window, cx) {
            return;
        }
        match owner {
            Some(view) => view.update(cx, |v, cx| v.land(true, window, cx)),
            None => self.rehome_focus(window, cx),
        }
        // Next-frame callbacks run before that frame draws: the second one sees the landing's frame drawn. A focus
        // that moved on since (a palette opened by the replayed key) is left alone.
        let (ws, landed) = (cx.weak_entity(), window.focused(cx));
        window.on_next_frame(move |window, _| {
            window.on_next_frame(move |window, cx| {
                if window.focused(cx) == landed
                    && landed.is_some()
                    && !crate::ui::focus_is_live(window, cx)
                    && !crate::ui::has_active_dialog(window, cx)
                {
                    let _ = ws.update(cx, |ws, cx| ws.rehome_focus(window, cx));
                }
            });
        });
    }

    /// While the tools panel floats as a sheet over the page, the keys belong in it: its shown tab, once the strip
    /// draws. A page shown or a region hidden under it (a thread that finished loading at launch, #230) never takes
    /// them. False when no sheet floats.
    pub(in crate::workspace) fn focus_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.dock.read(cx).is_overlay() {
            return false;
        }
        if let Some((panel, false)) = self.dock_focus(DockPlacement::Right, window, cx) {
            panel.focus(window, cx);
            self.dock.update(cx, |dock, cx| {
                dock.focus_shown_tab(DockPlacement::Right, cx)
            });
        }
        true
    }

    /// Where the keys go when the region holding them hides (the tools panel or sheet, Settings, the details card,
    /// a terminal's last tab): the floating sheet when one covers the page, else the shown thread's prompt, else the
    /// page's own focus.
    pub(in crate::workspace) fn rehome_focus(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.focus_sheet(window, cx) {
            return;
        }
        match self.current_thread() {
            Some(view) => view.update(cx, |v, cx| v.land(false, window, cx)),
            None => self.focus.focus(window, cx),
        }
    }

    /// Before a key dispatches: a focus that isn't drawn would send it from the window's root, where no workspace
    /// binding (⌘K, F6, ⌘B) matches. Land the focus, and run the key again from there when `replays` says so.
    /// Tab and Shift-Tab are the window root's: they start the walk at the top.
    pub(in crate::workspace) fn revive_keys(
        &mut self,
        key: &gpui::Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if key.is_modifier_key()
            || crate::ui::focus_is_live(window, cx)
            || crate::ui::tab_key(key, cx).is_some()
        {
            return;
        }
        self.land_focus(window, cx);
        if !crate::ui::focus_is_live(window, cx) {
            return; // a dialog, or a window in the background: the key goes on as it was
        }
        cx.stop_propagation();
        if !replays(key) {
            return;
        }
        let key = key.clone();
        window.defer(cx, move |window, cx| {
            window.dispatch_keystroke(key, cx);
        });
    }
}

/// Whether a key that met a dead focus runs again once the focus landed on the prompt: navigation keys, and ⌘/⌃
/// chords that don't send or edit the draft there. Return, Space, typed text and ⌥ alone (it types on macOS: ⌥A is
/// "å") only land the focus.
fn replays(key: &gpui::Keystroke) -> bool {
    let m = &key.modifiers;
    let k = key.key.as_str();
    let edits_draft = matches!(
        k,
        "enter" | "space" | "backspace" | "delete" | "x" | "v" | "z"
    );
    ((m.platform || m.control) && !edits_draft)
        || matches!(
            k,
            "escape" | "up" | "down" | "left" | "right" | "home" | "end" | "pageup" | "pagedown"
        )
        || k.strip_prefix('f').is_some_and(|n| n.parse::<u8>().is_ok())
}
