//! The right panel never takes the thread's room: on a narrow window (or one restored narrower than the panel it
//! saved) the panel gives up width until the page keeps [`MIN_CENTER`], down to [`MIN_RIGHT`]. Below that it floats
//! over the page as a modal sheet (T3's right panel under its inline breakpoint) instead of closing, and goes back
//! beside the page, at the width the user gave it, once the window is wide again (#173). A panel the user just opened
//! hides the sidebar first.

use super::Workspace;
use crate::ui::dock::DockPlacement;
use gpui::{Context, FocusHandle, Pixels, Window, px};

/// The thread page's narrowest: its composer card (the page less the lane's 24 px padding each side) keeps the full
/// control row (`composer::COMPACT_BELOW`, 560), and the header keeps the account chip whole (#69). T3 keeps 640.
pub(super) const MIN_CENTER: Pixels = px(608.);
/// The right panel's narrowest beside the page; below that it floats over it.
const MIN_RIGHT: Pixels = px(280.);
/// How much of the page a floating panel leaves showing at its left.
const SHEET_GAP: Pixels = px(48.);
/// The floating panel's backdrop, a control that closes it.
const BACKDROP_NAME: &str = "Close tools panel";

#[derive(Default)]
pub(super) struct RightFit {
    /// The width the user gave the panel, while fitting draws it narrower.
    want: Option<Pixels>,
    /// The width fitting set last: any other size since is the user's drag, which wins.
    set: Option<Pixels>,
    /// Whether the panel floated at the last check, and where the keys were when it started to.
    floating: bool,
    return_focus: Option<FocusHandle>,
    /// The window is narrow enough for a sheet, but Settings or a dialog was open: floating would take its keys and
    /// close it (#200), so the panel waits beside the page until the modal closes (`Workspace::render` refits).
    pub(super) held: bool,
}

impl RightFit {
    /// The width to save: the user's, never the fitted one.
    pub(super) fn saved_width(&self, live: Pixels) -> Pixels {
        match (self.want, self.set) {
            (Some(want), Some(set)) if set == live => want,
            _ => live, // a drag since the fit is the user's width
        }
    }
}

impl Workspace {
    /// Fits the open right panel to the window. `opened`: the user just opened it, so a sidebar in the way hides.
    pub(super) fn fit_right_dock(
        &mut self,
        opened: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let dock = self.dock.read(cx);
        let size = dock.dock_size(DockPlacement::Right).unwrap_or_default();
        let open = dock.is_dock_open(DockPlacement::Right);
        let fit = &mut self.layout.fit;
        if fit.set.is_some_and(|s| s != size) {
            (fit.want, fit.set) = (None, None);
        }
        if !open {
            fit.held = false;
            self.float_right(false, window, cx);
            return;
        }
        let want = fit.want.unwrap_or(size);
        let page = window.viewport_size().width - crate::ui::RAIL_W;
        let left = self.dock_width(DockPlacement::Left, cx);
        let room = page - left - MIN_CENTER;
        // Like T3's breakpoint, the window's width alone decides: an open sidebar never makes the panel a sheet over it.
        let narrow = page - MIN_CENTER < MIN_RIGHT;
        self.layout.fit.held = narrow && self.modal_open(window, cx) && !self.layout.fit.floating;
        let float = narrow && !self.layout.fit.held;
        // A sheet needs no room beside the page, so the sidebar stays as the user set it (#185).
        if room < MIN_RIGHT && opened && left > Pixels::ZERO && !narrow {
            // The toggle fits the panel again, without the sidebar.
            return self.toggle(DockPlacement::Left, window, cx);
        }
        let w = want.min(if float {
            page - SHEET_GAP
        } else {
            room.max(MIN_RIGHT)
        });
        self.dock.update(cx, |dock, cx| {
            dock.set_dock_size(DockPlacement::Right, w, window, cx)
        });
        let set = self.dock.read(cx).dock_size(DockPlacement::Right);
        let fit = &mut self.layout.fit;
        (fit.want, fit.set) = match set {
            Some(set) if set < want => (Some(want), Some(set)),
            _ => (None, None),
        };
        self.float_right(float, window, cx);
    }

    /// Settings or a dialog is open: a sheet that takes the keys would close or leave it (#200).
    pub(super) fn modal_open(&self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.settings_open || crate::ui::has_active_dialog(window, cx)
    }

    /// Floats the right panel over the page or puts it back beside it, then [`Self::sync_floating`].
    fn float_right(&mut self, float: bool, window: &mut Window, cx: &mut Context<Self>) {
        let name = float.then(|| BACKDROP_NAME.into());
        self.dock.update(cx, |dock, cx| dock.set_overlay(name, cx));
        self.sync_floating(window, cx);
    }

    /// A modal sheet takes the keys when it shows, and gives them back where they were when it closes (Esc, its
    /// backdrop, the toggle). Called on every dock change, since the backdrop closes the dock on its own.
    pub(super) fn sync_floating(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dock = self.dock.read(cx);
        let now = dock.is_overlay();
        let closed = !dock.is_dock_open(DockPlacement::Right);
        let fit = &mut self.layout.fit;
        if now == fit.floating {
            return;
        }
        fit.floating = now;
        if now {
            let focused = window.focused(cx);
            let panel = self.dock_focus(DockPlacement::Right, window, cx);
            // Keys already in the panel have nowhere in it to go back to once it closes.
            let inside = panel.as_ref().is_some_and(|(_, inside)| *inside);
            self.layout.fit.return_focus = focused.filter(|_| !inside);
            if let Some((panel, false)) = panel {
                panel.focus(window, cx);
                // Then onto its shown tab, a control a screen reader names, once the strip draws (#185).
                self.dock.update(cx, |dock, cx| {
                    dock.focus_shown_tab(DockPlacement::Right, cx)
                });
            }
            return;
        }
        let back = fit.return_focus.take();
        // Closed, the keys go back; widened back beside the page, only if they are still in the panel.
        let in_panel = self
            .dock_focus(DockPlacement::Right, window, cx)
            .is_some_and(|(_, inside)| inside);
        if closed || in_panel {
            match back {
                Some(f) => f.focus(window, cx),
                // Keys that were in the panel when it began to float land on the thread's composer (#222).
                None if closed => match self.current_thread() {
                    Some(v) => v.update(cx, |v, cx| v.land(false, window, cx)),
                    None => self.focus.focus(window, cx),
                },
                None => {}
            }
        }
    }
}
