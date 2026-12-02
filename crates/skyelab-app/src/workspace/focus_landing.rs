//! Rule 4 of the focus model (docs/gpui/keyboard.md): when the focused element goes away (an answered card's
//! buttons, a closed panel's tab) and nothing has the focus, it lands by one rule. In the thread that held it: its
//! waiting card's Deny, else its prompt. Else the floating tools panel's shown control, then the shown thread's
//! prompt, then the window. A focus that moved somewhere (a terminal, a browser) is never taken.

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
        if owner.is_none()
            && self.dock.read(cx).is_overlay()
            && let Some((panel, _)) = self.dock_focus(DockPlacement::Right, window, cx)
        {
            panel.focus(window, cx);
            self.dock.update(cx, |dock, cx| {
                dock.focus_shown_tab(DockPlacement::Right, cx)
            });
            return;
        }
        let to_card = owner.is_some();
        match owner.or_else(|| self.current_thread()) {
            Some(view) => view.update(cx, |v, cx| v.land(to_card, window, cx)),
            None => self.focus.focus(window, cx),
        }
    }
}
