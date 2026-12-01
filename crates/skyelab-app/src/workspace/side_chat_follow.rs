//! Side chat tabs follow their thread (#144, T3's per-thread right-panel surfaces): while another thread shows, its
//! side chats leave the right dock, still running, and come back when their thread shows again.

use crate::ui::dock::{DockPlacement, PanelId, panel_handle};
use crate::workspace::Workspace;
use crate::workspace::center::Page;
use gpui::{Context, Window};

impl Workspace {
    /// Hides the side chats of threads not shown and brings back the shown thread's. Only tabs this took out come
    /// back: one the user closed stays closed. Pages with no thread (Welcome, Pull requests) leave them as they are.
    pub(in crate::workspace) fn sync_side_chats(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shown = match &self.page {
            Page::Thread(_) => self
                .current_thread()
                .and_then(|v| v.read(cx).thread.as_ref().map(|t| t.id)),
            Page::RemoteThread(_) | Page::Compare(_) => None,
            _ => return,
        };
        let open = self.dock.read(cx).is_dock_open(DockPlacement::Right);
        let tabs = self.dock.read(cx).tabs(DockPlacement::Right);
        let active = tabs.and_then(|t| t.panels.get(t.active_ix).copied());
        let mut select = None;
        for panel in self.side_chats.clone() {
            let id: PanelId = panel.entity_id().into();
            let docked = self.dock.read(cx).panel(id).is_some();
            let (mine, away) = {
                let p = panel.read(cx);
                (Some(p.parent_id) == shown, p.away)
            };
            if !mine && docked {
                panel.update(cx, |p, _| p.away = Some(active == Some(id)));
                self.dock
                    .update(cx, |dock, cx| dock.remove_panel(panel, window, cx));
            } else if let (true, false, Some(was_active)) = (mine, docked, away) {
                panel.update(cx, |p, _| p.away = None);
                self.dock.update(cx, |dock, cx| {
                    let view = panel_handle(panel.clone());
                    dock.add_panel_view(view, DockPlacement::Right, None, window, cx)
                });
                if was_active {
                    select = Some(id);
                }
            }
        }
        self.dock.update(cx, |dock, cx| {
            if let Some(id) = select {
                dock.select_panel(id, window, cx);
            }
            // Taking tabs out or putting them back never opens or closes the dock by itself.
            if dock.is_dock_open(DockPlacement::Right) != open {
                dock.toggle_dock(DockPlacement::Right, window, cx);
            }
        });
    }
}
