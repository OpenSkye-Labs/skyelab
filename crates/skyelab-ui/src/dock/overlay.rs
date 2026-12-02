//! The right dock as a sheet over the page (T3's right panel below its inline breakpoint): a modal layer whose
//! backdrop closes it, the page under it out of the accessibility tree, and Esc bound by the app in [`OVERLAY_CONTEXT`].
//! It slides in [`motion::SHEET_SLIDE`] and fades in over [`motion::SHEET`] while the backdrop dims the page (T3's
//! `bg-background/60`); a close (any path: [`DockArea::toggle_dock`]) keeps it over the page while the renderer's
//! close runs, fading the backdrop with it. Reduce Motion skips both.

use super::{DockArea, DockPlacement};
use crate::ActiveTheme as _;
use crate::FocusTrapExt as _;
use crate::TestSupportExt as _;
use crate::motion;
use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, ElementId, InteractiveElement as _,
    IntoElement, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window, div, prelude::FluentBuilder as _, px,
};

/// What the area remembers about the sheet between draws.
#[derive(Default)]
pub(super) struct Sheet {
    /// Times it appeared: each appearance keys one slide-in.
    opens: u64,
    /// It showed at the last draw.
    shown: bool,
    /// Closed while floating: drawn over the page until the renderer's close settles.
    pub closing: bool,
}

/// How much of the page the backdrop dims, at rest (T3's `bg-background/60`).
const DIM: f32 = 0.6;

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

    /// The sheet takes the keys: its shown panel now, then that panel's tab once the strip draws (a lone panel keeps
    /// them, its root naming itself).
    fn land_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let group = self.group(DockPlacement::Right);
        if let Some(panel) = group.panels.get(group.active_ix) {
            panel.focus_handle(cx).focus(window, cx);
        }
        self.focus_shown_tab(DockPlacement::Right, cx);
    }

    /// Whether the right dock floats over the page: overlay mode, and open. A zoomed group still draws over everything;
    /// it floats once zoomed out.
    pub fn is_overlay(&self) -> bool {
        self.overlay.is_some() && self.is_dock_open(DockPlacement::Right)
    }

    /// Counts each appearance of the sheet, and ends a close the renderer no longer draws. Called at each draw.
    pub(super) fn track_sheet(&mut self) {
        let open = self.is_overlay();
        if open && !self.sheet.shown {
            self.sheet.opens += 1;
        }
        self.sheet.shown = open;
        let right_open = self.is_dock_open(DockPlacement::Right);
        if right_open || self.renderer.closed_dock_extent(DockPlacement::Right) <= px(0.) {
            self.sheet.closing = false;
        }
    }

    /// Whether the sheet draws over the page: floating, or sliding out after a close.
    pub(super) fn sheet_shown(&self) -> bool {
        self.is_overlay() || self.sheet.closing
    }

    /// The backdrop and the floating right dock, drawn over the row.
    pub(super) fn render_overlay(&self, dock: AnyElement, cx: &mut Context<Self>) -> AnyElement {
        let name = self.overlay.clone().unwrap_or_default();
        let theme = cx.theme();
        let open = self.is_overlay();
        // Closing: how much of the sheet the renderer still draws, which the backdrop and the sheet fade with.
        let width = self.dock_size(DockPlacement::Right).unwrap_or_default();
        let left = match open {
            true => 1.,
            false if width > px(0.) => {
                (self.renderer.closed_dock_extent(DockPlacement::Right) / width).clamp(0., 1.)
            }
            false => 0.,
        };
        let entrance = |name: &'static str| ElementId::NamedInteger(name.into(), self.sheet.opens);
        let ease = || Animation::new(motion::SHEET).with_easing(motion::ease_out_quad);
        let (dim, dark) = (theme.background, theme.is_dark());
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
                    .debug_selector(|| "dock-overlay-backdrop".into())
                    .test_support()
                    .absolute()
                    .inset_0()
                    // Still over the page while the sheet slides out, so a click there lands nowhere half-closed.
                    .occlude()
                    .when(open, |d| {
                        d.role(gpui::accesskit::Role::Button)
                            .aria_label(name)
                            .on_click(close)
                            // Its centre can sit under the sheet, so a press doesn't fall back to a click there.
                            .on_a11y_action(gpui::accesskit::Action::Click, press)
                    })
                    .with_animation(entrance("dock-overlay-dim"), ease(), move |d, t| {
                        d.bg(dim.opacity(DIM * t * left))
                    }),
            )
            .child({
                let sheet = div()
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
                    .child(dock);
                // A modal: Tab and Shift-Tab cycle inside it, never reaching the page it covers. Sliding out after
                // a close it covers nothing, so the keys typed meanwhile go to the page.
                let sheet = match self.is_overlay() {
                    true => sheet.modal_trap("dock-overlay-trap", &self.overlay_focus),
                    false => sheet.focus_trap("dock-overlay-trap", &self.overlay_focus),
                };
                sheet
                    // Keys moved into the sheet from the page under it land on its shown tab, as when it opens.
                    .on_land({
                        let area = cx.weak_entity();
                        move |window, cx| {
                            let _ = area.update(cx, |area, cx| area.land_keys(window, cx));
                        }
                    })
                    .with_animation(entrance("dock-overlay-in"), ease(), move |d, t| {
                        let ink = t * left;
                        d.right(px(-motion::SHEET_SLIDE * (1. - t)))
                            .opacity(ink)
                            // t³: no group compositing, so a half-faded sheet would show its shadow as a slab.
                            .shadow(motion::overlay_shadow(ink.powi(3), dark))
                    })
            })
            .into_any_element()
    }

    pub(super) fn close_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_overlay() {
            self.toggle_dock(DockPlacement::Right, window, cx);
        }
    }
}
