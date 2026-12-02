//! Showing and hiding the docks: the toggles, and the hidden sidebar's restore handle.

use super::super::{ToggleBottomPanel, ToggleSidebar, Workspace};
use super::{RESTORE_AFTER, RestoreSidebar};
use crate::ui::ActiveTheme as _;
use crate::ui::dock::DockPlacement;
use gpui::{Context, IntoElement, Pixels, Window, prelude::*, px};

impl Workspace {
    pub(in crate::workspace) fn toggle(
        &mut self,
        at: DockPlacement,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.dock.read(cx).is_dock_open(at) {
            // A zoomed group in a closed dock draws nothing and has no Zoom Out: end the zoom first.
            if self.dock.read(cx).is_zoomed() {
                self.dock
                    .update(cx, |dock, cx| dock.set_zoomed_out(window, cx));
            }
        }
        if at == DockPlacement::Left {
            // A toggle mid-drag ends the edge drag: its release listener is gone with the open sidebar.
            self.dock_skin.sidebar_drag.take();
        }
        self.dock
            .update(cx, |dock, cx| dock.toggle_dock(at, window, cx));
        let opened = at == DockPlacement::Right && self.dock.read(cx).is_dock_open(at);
        self.fit_right_dock(opened, window, cx);
    }

    pub(in crate::workspace) fn toggle_sidebar(
        &mut self,
        _: &ToggleSidebar,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle(DockPlacement::Left, window, cx);
    }

    /// T3's restore handle: with the sidebar hidden, a 16x64 px strip 8 px in from the window's left edge, centred
    /// down it, that shows a bar on hover. A click shows the sidebar at its last width; a drag shows it at the
    /// pointer ([`Self::restore_drag_move`]).
    pub(in crate::workspace) fn sidebar_restore_edge(
        &self,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement> {
        if self.dock.read(cx).is_dock_open(DockPlacement::Left) {
            return None;
        }
        let bar = cx.theme().border;
        let width = self
            .dock
            .read(cx)
            .dock_size(DockPlacement::Left)
            .unwrap_or(crate::ui::dock::PANEL_MIN_SIZE);
        Some(
            gpui::div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(px(8.))
                .flex()
                .items_center()
                .child(
                    gpui::div()
                        .id("sidebar-restore")
                        .role(gpui::accesskit::Role::Button)
                        .aria_label("Show sidebar")
                        .group("sidebar-restore")
                        .debug_selector(|| "sidebar-restore".into())
                        .w(px(16.))
                        .h(px(64.))
                        .cursor(gpui::CursorStyle::ResizeRight)
                        .child(
                            gpui::div()
                                .w(px(8.))
                                .h_full()
                                .rounded_md()
                                .group_hover("sidebar-restore", |s| s.bg(bar)),
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.toggle(DockPlacement::Left, window, cx)
                        }))
                        .on_drag(RestoreSidebar(width), |d, _, _, cx| {
                            let width = d.0;
                            cx.new(|_| RestoreSidebar(width))
                        }),
                ),
        )
    }

    /// A drag from the restore handle: past [`RESTORE_AFTER`] the sidebar shows at the pointer's width (clamped
    /// like a resize), back under it hides again at its old width; wherever it is on release stays. Instant, as T3's is mid-drag.
    pub(in crate::workspace) fn restore_drag_move(
        &mut self,
        e: &gpui::DragMoveEvent<RestoreSidebar>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let x = (e.event.position.x - e.bounds.left()).max(Pixels::ZERO);
        let show = x >= RESTORE_AFTER;
        let max = e.bounds.size.width
            - self.dock_width(DockPlacement::Right, cx)
            - crate::ui::dock::PANEL_MIN_SIZE;
        self.dock.update(cx, |dock, cx| {
            if dock.is_dock_open(DockPlacement::Left) != show {
                dock.toggle_dock(DockPlacement::Left, window, cx);
            }
            // Hidden again: keep the width it had before the drag.
            let width = if show { x.min(max) } else { e.drag(cx).0 };
            dock.set_dock_size(DockPlacement::Left, width, window, cx);
        });
    }

    /// A drag of the sidebar's edge was released past `center_skin::HIDE_BELOW`: hide it the way the toggle does,
    /// and keep the width it had before the drag (the dock clamped it to the minimum), so it comes back at that width.
    pub(in crate::workspace) fn hide_sidebar_from_drag(
        &mut self,
        width: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.dock.read(cx).is_dock_open(DockPlacement::Left) {
            return;
        }
        self.toggle(DockPlacement::Left, window, cx);
        self.dock.update(cx, |dock, cx| {
            dock.set_dock_size(DockPlacement::Left, width, window, cx)
        });
    }

    pub(in crate::workspace) fn toggle_bottom(
        &mut self,
        _: &ToggleBottomPanel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let opening = !self.dock.read(cx).is_dock_open(DockPlacement::Bottom);
        // The terminal opens under a floating sheet's scrim: close the sheet first, as a click outside it does, so
        // the terminal's keys aren't the page's under a modal.
        if opening && self.dock.read(cx).is_overlay() {
            self.toggle(DockPlacement::Right, window, cx);
        }
        self.toggle(DockPlacement::Bottom, window, cx);
        // T3's ⌘J opens a shell, not an empty drawer.
        let restoring = !self.terms.restoring.is_empty();
        if opening && !restoring && !self.terminals.iter().any(|t| t.read(cx).docked) {
            self.new_terminal(&super::super::NewTerminal, window, cx);
        }
    }
}
