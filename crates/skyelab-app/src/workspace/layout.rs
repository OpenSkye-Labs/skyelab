//! The window's layout: the right tool dock (Changes, Browser, Devices), the page header with the dock toggles, and
//! saving the window frame, right dock and current page to settings.toml.

use super::{CONTEXT, ToggleBottomPanel, ToggleSidebar, Workspace};
use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::ui::SkyeIcon;
use crate::ui::dock::{DockEvent, DockPlacement, Panel, PanelId, panel_handle};
use crate::ui::h_flex;
use gpui::{
    App, AppContext as _, Context, Div, Entity, Global, IntoElement, KeyBinding, NoAction, Pixels,
    Task, Window, actions, prelude::*, px,
};
use skyelab_core::{AppSettings, WindowLayout};
use std::path::PathBuf;
use std::time::Duration;

#[path = "layout_toggle.rs"]
mod toggle;

actions!(
    skyelab,
    [
        ToggleRightPanel,
        ToggleThreadDetails,
        CloseTab,
        HideRightPanel
    ]
);

pub(crate) const TOGGLE_RIGHT_KEY: &str = if super::MAC {
    "cmd-alt-r"
} else {
    "ctrl-alt-r"
};
/// T3's thread details key.
/// T3's mod+w closes the right panel's active tab, never the window; a focused terminal's own binding wins.
pub(crate) const CLOSE_TAB_KEY: &str = if super::MAC { "cmd-w" } else { "ctrl-w" };
pub(crate) const TOGGLE_DETAILS_KEY: &str = if super::MAC {
    "cmd-shift-b"
} else {
    "ctrl-shift-b"
};
/// The right dock's width until the user resizes it.
pub(super) const RIGHT_DEFAULT_W: Pixels = px(560.);
/// A saved width under this restores at [`RIGHT_DEFAULT_W`]: builds from 2026-11-26 to 2026-12-01 saved the width a
/// narrow window squeezed the panel to as the user's, and diffs and files can't be read that narrow (#251).
const RIGHT_RESTORE_FLOOR: i32 = 400;
/// A layout change is saved once it has been quiet this long (a resize drag fires on every frame).
const SAVE_AFTER: Duration = Duration::from_millis(600);

pub(super) fn bind_keys(cx: &mut App) {
    super::thread::composer::bind_keys(cx); // the thread composer's keys too: one call site in workspace::init
    cx.bind_keys([
        KeyBinding::new(TOGGLE_RIGHT_KEY, ToggleRightPanel, Some(CONTEXT)),
        KeyBinding::new(CLOSE_TAB_KEY, CloseTab, Some(CONTEXT)),
        // The floating panel is modal: Esc closes it (a field or terminal inside keeps its own Esc).
        KeyBinding::new(
            "escape",
            HideRightPanel,
            Some(crate::ui::dock::OVERLAY_CONTEXT),
        ),
    ]);
    // Off macOS a ctrl- binding would steal the key from a focused shell (ctrl-w deletes a word).
    if !super::MAC {
        cx.bind_keys([
            KeyBinding::new(TOGGLE_RIGHT_KEY, NoAction, Some("Terminal")),
            KeyBinding::new(CLOSE_TAB_KEY, NoAction, Some("Terminal")),
        ]);
    }
}

/// Which docks are open, for the toggles' pressed state.
#[derive(Default, Clone, Copy)]
pub struct DockToggles {
    /// The floating thread details card.
    pub details: bool,
    pub left: bool,
    pub right: bool,
    pub bottom: bool,
}

/// Each window's [`DockToggles`]: windows have their own docks, and a thread view drawn in two windows shows each
/// one's toggles.
#[derive(Default)]
pub struct WindowDocks(pub std::collections::HashMap<gpui::WindowId, DockToggles>);

impl Global for WindowDocks {}

/// `window`'s dock toggles.
pub fn docks(window: &Window, cx: &App) -> DockToggles {
    docks_of(window.window_handle(), cx)
}

pub(crate) fn docks_of(window: gpui::AnyWindowHandle, cx: &App) -> DockToggles {
    cx.try_global::<WindowDocks>()
        .and_then(|d| d.0.get(&window.window_id()).copied())
        .unwrap_or_default()
}

/// The page's top row (T3's WorkspacePageHeader): 52 px, beside the sidebar's first row. With the sidebar hidden on
/// macOS the traffic lights sit over its start, so it leaves them room.
pub(crate) fn page_header(window: &Window, cx: &App) -> Div {
    let open = docks(window, cx);
    crate::ui::header(cx.theme())
        .when(super::MAC && !open.left, |h| {
            h.pl(crate::ui::MAC_TOP_PAD + gpui::px(8.))
        })
        // Windows: the caption buttons sit over the top row's end while nothing is docked right of the page.
        .when(crate::ui::window_controls::drawn() && !open.right, |h| {
            h.pr(crate::ui::window_controls::WINDOW_CONTROLS_W)
        })
}

/// The page header's panel toggles. `thread`: the page shows a thread; Bots, Pull requests and Issues don't, so they
/// leave out Toggle thread details and Toggle tools panel, which only serve one (#262).
pub(crate) fn panel_toggles(window: &Window, cx: &App, thread: bool) -> impl IntoElement {
    h_flex()
        .id("panel-toggles")
        .map(crate::ui::no_drag)
        .flex_shrink_0()
        .gap_0p5()
        .children(
            dock_toggles(docks(window, cx))
                .into_iter()
                .filter(move |(thread_only, _)| thread || !thread_only)
                .map(|(_, b)| b),
        )
}

/// Each toggle, after whether it only serves a thread.
fn dock_toggles(open: DockToggles) -> Vec<(bool, Button)> {
    // The tooltip shows the action's key binding for this OS.
    let toggle = |id: &'static str,
                  icon: SkyeIcon,
                  on: bool,
                  tip: &'static str,
                  action: &dyn gpui::Action| {
        let action = action.boxed_clone();
        Button::new(id)
            .debug_selector(move || id.into())
            .ghost()
            .xsmall()
            .icon(icon)
            .toggled(on)
            .tooltip_with_action(tip, action.as_ref(), Some(CONTEXT))
            .on_click(move |_, window, cx| {
                crate::workspace::dispatch(action.boxed_clone(), window, cx)
            })
    };
    vec![
        (
            true,
            toggle(
                "toggle-details",
                SkyeIcon::SquareMenu,
                open.details,
                "Toggle thread details",
                &ToggleThreadDetails,
            ),
        ),
        (
            false,
            toggle(
                "toggle-sidebar",
                SkyeIcon::PanelLeft,
                open.left,
                "Toggle sidebar",
                &ToggleSidebar,
            ),
        ),
        (
            false,
            toggle(
                "toggle-bottom",
                SkyeIcon::PanelBottom,
                open.bottom,
                "Toggle terminal",
                &ToggleBottomPanel,
            ),
        ),
        (
            true,
            toggle(
                "toggle-right",
                SkyeIcon::PanelRight,
                open.right,
                "Toggle tools panel",
                &ToggleRightPanel,
            ),
        ),
    ]
}

/// What the hidden sidebar's edge handle drags (the width it had, for a drag that ends hidden); it draws nothing.
pub(super) struct RestoreSidebar(Pixels);

impl Render for RestoreSidebar {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui::Empty
    }
}

/// T3's restore handle shows the sidebar once a drag from it is this far from the window's edge.
pub(super) const RESTORE_AFTER: Pixels = px(48.);

/// Where the layout is saved, this window's current layout, and the pending debounced save.
#[derive(Default)]
pub(super) struct LayoutStore {
    pub(super) path: Option<PathBuf>,
    save: Option<Task<()>>,
    /// A save is waiting; quitting writes at once instead.
    pending: bool,
    _quit: Option<gpui::Subscription>,
    /// How the right panel is fitted to the window.
    pub(super) fit: super::dock_fit::RightFit,
}

/// Writes `windows` as the list to reopen at launch (replacing an older file's single slot).
pub(super) fn write_layouts(
    path: &std::path::Path,
    windows: Vec<WindowLayout>,
) -> anyhow::Result<()> {
    AppSettings::update(path, |s| {
        s.windows = windows;
        s.window = None;
    })
    .map(|_| ())
}

impl Workspace {
    pub(super) fn toggle_right(
        &mut self,
        _: &ToggleRightPanel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.page.is_full() {
            return; // no thread for the tools panel to serve; its toggle isn't drawn either
        }
        self.toggle(DockPlacement::Right, window, cx);
    }

    /// Opens or closes the floating thread details card (T3's ⌘⇧B). It stays open while you work, until toggled
    /// or Esc; while it covers the chat column a click outside closes it too (`render::details_card`).
    pub(super) fn toggle_details(
        &mut self,
        _: &ToggleThreadDetails,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.page.is_full() {
            return;
        }
        if self.details_open {
            self.close_details(window, cx);
        } else {
            self.set_details_open(true, cx);
        }
    }

    /// Closes the card. Focus inside it (the pull request field) goes where a hidden region's keys go
    /// (`rehome_focus`).
    pub(super) fn close_details(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use gpui::Focusable as _;
        if self.details.focus_handle(cx).contains_focused(window, cx) {
            self.rehome_focus(window, cx);
        }
        self.set_details_open(false, cx);
    }

    pub(super) fn set_details_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.details_open != open {
            self.details_open = open;
            self.poll_usage(cx);
            // The toggles are drawn by the page header, a view of their own.
            self.sync_toggles(cx);
            self.center.update(cx, |_, cx| cx.notify());
            self.details_follow(open, cx);
        }
    }

    /// Adds a tool (Changes, a browser, Devices) to the right dock and opens the dock, so the thread keeps the center.
    pub(super) fn add_right_panel<P: Panel>(
        &mut self,
        panel: Entity<P>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let plus = crate::ui::dock::PanelId::from(self.surfaces.entity_id());
        self.dock.update(cx, |dock, cx| {
            let id = crate::ui::dock::PanelId::from(panel.entity_id());
            // Before the "+" (Open a surface), which stays the last tab, as T3's and Zed's add button (#260).
            let before = (dock.tabs(DockPlacement::Right))
                .and_then(|g| g.panels.iter().position(|p| *p == plus))
                .filter(|_| dock.panel(id).is_none());
            match before {
                Some(ix) => {
                    dock.insert_panel_view(
                        panel_handle(panel),
                        DockPlacement::Right,
                        ix,
                        window,
                        cx,
                    );
                    dock.select_panel(id, window, cx);
                }
                None => {
                    dock.add_panel_view(panel_handle(panel), DockPlacement::Right, None, window, cx)
                }
            }
            if !dock.is_dock_open(DockPlacement::Right) {
                dock.toggle_dock(DockPlacement::Right, window, cx);
            }
        });
        // Opened like the toggle opens it: never narrower than the thread's minimum.
        self.fit_right_dock(true, window, cx);
    }

    /// Shows a tool already in the right dock: opens the dock first, or the selection lands on a hidden view.
    pub(super) fn show_right_panel(
        &mut self,
        id: crate::ui::dock::PanelId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.dock.update(cx, |dock, cx| {
            if !dock.is_dock_open(DockPlacement::Right) {
                dock.toggle_dock(DockPlacement::Right, window, cx);
            }
            dock.select_panel(id, window, cx);
        });
        self.fit_right_dock(true, window, cx);
    }

    /// Whether `panel` is the shown tab of the dock at `at`, with that dock open.
    pub(super) fn dock_shows(
        &self,
        at: DockPlacement,
        panel: crate::ui::dock::PanelId,
        cx: &App,
    ) -> bool {
        let dock = self.dock.read(cx);
        let group = dock.tabs(at).filter(|_| dock.is_dock_open(at));
        group.is_some_and(|g| g.panels.get(g.active_ix) == Some(&panel))
    }

    /// A dock changed: refresh the toggles, and save the layout once things settle.
    pub(super) fn dock_changed(
        &mut self,
        e: &DockEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match e {
            DockEvent::LayoutChanged => {
                self.sync_floating(window, cx);
                self.sync_toggles(cx);
                self.schedule_layout_save(window, cx);
            }
            // A tab's ×: closed the way its menu's Close tab does, so a busy shell or an unsaved Preview asks first.
            DockEvent::CloseRequested(group, id) => {
                let terminal = self
                    .terminals
                    .iter()
                    .find(|t| PanelId::from(t.entity_id()) == *id)
                    .cloned();
                match terminal {
                    Some(t) => self.close_terminal_tab(&t, window, cx),
                    None => self.close_right_panels(vec![*id], group.clone(), window, cx),
                }
            }
        }
    }

    pub(super) fn sync_toggles(&self, cx: &mut Context<Self>) {
        let dock = self.dock.read(cx);
        let open = DockToggles {
            details: self.details_open,
            left: dock.is_dock_open(DockPlacement::Left),
            right: dock.is_dock_open(DockPlacement::Right),
            bottom: dock.is_dock_open(DockPlacement::Bottom),
        };
        let id = self.window_handle.window_id();
        cx.default_global::<WindowDocks>().0.insert(id, open);
        cx.notify();
    }

    /// Saves to `path` from now on and restores the right dock from `saved`. Only the app calls this, so tests never
    /// write the user's settings.toml.
    pub fn restore_layout(
        &mut self,
        path: Option<PathBuf>,
        saved: Option<&WindowLayout>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(saved) = saved {
            self.restore_page(&saved.view, window, cx);
            self.restore_terminals(saved.terminals.clone(), window, cx);
            self.dock.update(cx, |dock, cx| {
                if saved.right_panel_width > 0 {
                    let w = match saved.right_panel_width {
                        n if n < RIGHT_RESTORE_FLOOR => RIGHT_DEFAULT_W,
                        n => px(n as f32),
                    };
                    dock.set_dock_size(DockPlacement::Right, w, window, cx);
                }
                if saved.right_panel_open != dock.is_dock_open(DockPlacement::Right) {
                    dock.toggle_dock(DockPlacement::Right, window, cx);
                }
            });
            self.fit_right_dock(false, window, cx);
        }
        self.layout.path = path;
        // A change in the last moments before quitting would otherwise never be written.
        self.layout._quit = Some(cx.on_app_quit(|this, cx| {
            // Windows closing as the app quits stay in the list: they all reopen.
            super::windows::quitting(cx);
            let pending = std::mem::take(&mut this.layout.pending);
            let write = this.layout.path.clone().filter(|_| pending);
            let windows = super::windows::open_layouts(cx);
            async move {
                if let Some(path) = write {
                    let _ = write_layouts(&path, windows);
                }
            }
        }));
        self._window_bounds = Some(cx.observe_window_bounds(window, |this, window, cx| {
            // GPUI checks a shown tooltip against the frame before, so a tooltip whose element moved stays drawn: ask
            // for a draw after the resize's own. Next-frame callbacks run before that tick's draw, hence two.
            cx.on_next_frame(window, |_, window, _| {
                window.on_next_frame(|window, _| window.refresh())
            });
            this.fit_right_dock(false, window, cx);
            this.schedule_layout_save(window, cx)
        }));
        self.sync_toggles(cx);
        // A new window joins the saved list without waiting for its first move.
        self.schedule_layout_save(window, cx);
    }

    pub(super) fn schedule_layout_save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.layout.path.clone() else {
            return;
        };
        if super::windows::is_hidden(self.window_handle, cx) {
            return; // the hidden hub's save would empty the saved list
        }
        let dock = self.dock.read(cx);
        let layout = skyelab_core::WindowLayout {
            // A saved remote page still waiting for its machine stays saved, not "welcome".
            view: match (&self.page, &self.env.restore) {
                (super::center::Page::Welcome, Some((host, id))) => format!("remote:{host}#{id}"),
                _ => self.page.key(cx),
            },
            terminals: self.terminal_layouts(cx),
            ..crate::window_layout::to_layout(
                window.window_bounds().get_bounds(),
                dock.is_dock_open(DockPlacement::Right),
                self.layout.fit.saved_width(
                    dock.dock_size(DockPlacement::Right)
                        .unwrap_or(RIGHT_DEFAULT_W),
                ),
            )
        };
        super::windows::set_layout(self.window_handle, layout, cx);
        self.layout.pending = true;
        // A newer change replaces (cancels) the pending save: only the settled layout is written.
        self.layout.save = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SAVE_AFTER).await;
            let Ok(windows) = this.update(cx, |this, cx| {
                this.layout.pending = false;
                super::windows::open_layouts(cx)
            }) else {
                return;
            };
            let saved = cx
                .background_spawn(async move { write_layouts(&path, windows) })
                .await;
            if let Err(e) = saved {
                eprintln!("couldn't save the window layout: {e:#}");
            }
        }));
    }
}
