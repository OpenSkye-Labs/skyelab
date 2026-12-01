//! The right dock as a sheet over the page (T3's right panel below its inline breakpoint): a modal layer whose
//! backdrop closes it, the page under it out of the accessibility tree, and Esc bound by the app in [`OVERLAY_CONTEXT`].

use super::{DockArea, DockPlacement};
use crate::ActiveTheme as _;
use crate::FocusTrapExt as _;
use crate::TestSupportExt as _;
use gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div,
};

/// The key context around the floating dock, for the app's Esc binding.
pub const OVERLAY_CONTEXT: &str = "DockOverlay";

impl DockArea {
    /// `Some(name)` floats the right dock over the page, with a backdrop named `name` that closes it; `None` puts it
    /// back beside the page.
    pub fn set_overlay(&mut self, name: Option<SharedString>, cx: &mut Context<Self>) {
        if self.overlay != name {
            self.overlay = name;
            cx.notify();
        }
    }

    /// Gives the keys to the shown tab of `at`'s strip at its next draw: a named control, where a panel's own handle
    /// is a bare container a screen reader can't name (#185). Its tabs exist only once the dock draws.
    pub fn focus_shown_tab(&mut self, at: DockPlacement, cx: &mut Context<Self>) {
        self.tab_focus = Some(at);
        cx.notify();
    }

    /// Whether the right dock floats over the page: overlay mode, and open. A zoomed group still draws over everything;
    /// it floats once zoomed out.
    pub fn is_overlay(&self) -> bool {
        self.overlay.is_some() && self.is_dock_open(DockPlacement::Right)
    }

    /// The backdrop and the floating right dock, drawn over the row.
    pub(super) fn render_overlay(&self, dock: AnyElement, cx: &mut Context<Self>) -> AnyElement {
        let name = self.overlay.clone().unwrap_or_default();
        let theme = cx.theme();
        let close = cx.listener(|area, _, window, cx| area.close_overlay(window, cx));
        let area = cx.weak_entity();
        let press = move |_: Option<&gpui::accesskit::ActionData>,
                          window: &mut Window,
                          cx: &mut gpui::App| {
            let _ = area.update(cx, |area, cx| area.close_overlay(window, cx));
        };
        div()
            .absolute()
            .inset_0()
            .child(
                div()
                    .id("dock-overlay-backdrop")
                    .test_support()
                    .absolute()
                    .inset_0()
                    .occlude()
                    .role(gpui::accesskit::Role::Button)
                    .aria_label(name)
                    .on_click(close)
                    // Its centre can sit under the sheet, so a press doesn't fall back to a click there.
                    .on_a11y_action(gpui::accesskit::Action::Click, press),
            )
            .child(
                div()
                    .id("dock-overlay")
                    .debug_selector(|| "dock-overlay".into())
                    .key_context(OVERLAY_CONTEXT)
                    .absolute()
                    .top_0()
                    .right_0()
                    .h_full()
                    .flex()
                    .occlude()
                    .border_l_1()
                    .border_color(theme.border)
                    .bg(theme.background)
                    .shadow(crate::motion::overlay_shadow(1., theme.is_dark()))
                    .child(dock)
                    // A modal: Tab and Shift-Tab cycle inside it, never reaching the page it covers.
                    .focus_trap("dock-overlay-trap", &self.overlay_focus),
            )
            .into_any_element()
    }

    fn close_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_overlay() {
            self.toggle_dock(DockPlacement::Right, window, cx);
        }
    }
}
