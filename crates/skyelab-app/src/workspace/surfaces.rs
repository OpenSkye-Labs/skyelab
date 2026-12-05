//! The right dock's first tab (T3's "Open a surface"): what the dock can show, each with its letter. A letter opens it
//! while the tab has focus; a surface the shown thread can't have is greyed out.

use super::thread::ThreadView;
use super::{
    NewTerminal, OpenBrowser, OpenDevices, Workspace,
    files::{OpenFileTree, SearchFiles},
};
use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::Kbd;
use crate::ui::SkyeIcon;
use crate::ui::TestSupportExt as _;
use crate::ui::dock::{BasePanel, Panel};
use crate::ui::{Icon, v_flex};
use gpui::{
    Action, App, Context, Entity, FocusHandle, Focusable, IntoElement, KeyBinding, Render,
    Subscription, Window, actions, div, prelude::*,
};

actions!(
    skyelab,
    [
        OpenThreadChanges,
        OpenThreadPr,
        OpenSideChat,
        /// The picker's Terminal: a shell in the drawer, and the picker put away when it was all the panel held.
        OpenSurfaceTerminal
    ]
);

const CONTEXT: &str = "Surfaces";

pub(super) fn bind_keys(cx: &mut App) {
    let c = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("b", OpenBrowser, c),
        KeyBinding::new("t", OpenSurfaceTerminal, c),
        KeyBinding::new("f", OpenFileTree, c),
        KeyBinding::new("/", SearchFiles, c),
        KeyBinding::new("d", OpenThreadChanges, c),
        KeyBinding::new("p", OpenThreadPr, c),
        KeyBinding::new("m", OpenDevices, c),
        KeyBinding::new("s", OpenSideChat, c),
        // The picker is the right panel's way in: Esc puts it away, as on Devices.
        KeyBinding::new("escape", super::layout::HideRightPanel, c),
    ]);
}

/// Which surfaces the shown thread can open; the tab redraws only when this changes.
#[derive(Clone, Copy, PartialEq, Default)]
struct Avail {
    thread: bool,
    /// The thread's folder is on this machine: Search reads it here.
    local: bool,
    pr: bool,
    side_chat: bool,
    /// A new-thread draft: no thread yet to open a side chat from.
    draft: bool,
}

/// Another machine's thread has Files and Diff when it speaks 1.12 (R6); Search stays this machine's.
fn avail(v: &ThreadView, cx: &App) -> Avail {
    let row = v.thread.as_ref();
    Avail {
        thread: v.remote.is_none() || v.remote_speaks_git(cx),
        local: v.remote.is_none(),
        pr: v.shown_pr_url(cx).is_some(),
        side_chat: row.is_some_and(|t| t.side_of.is_none()),
        draft: row.is_none(),
    }
}

/// A surface: its icon, name, letter, whether the thread can have it, why not (T3's unavailable hints), and the
/// action that opens it.
type Row = (
    SkyeIcon,
    &'static str,
    &'static str,
    bool,
    &'static str,
    Box<dyn Action>,
);

pub struct SurfacesPanel {
    focus: FocusHandle,
    avail: Avail,
    _sub: Option<Subscription>,
}

impl SurfacesPanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            avail: Avail::default(),
            _sub: None,
        }
    }

    /// Files and Diff, and Search, are on for the thread followed (tests).
    #[cfg(test)]
    pub(in crate::workspace) fn offers(&self) -> (bool, bool) {
        (self.avail.thread, self.avail.thread && self.avail.local)
    }

    /// Pull request is on for the thread followed (tests).
    #[cfg(test)]
    pub(in crate::workspace) fn offers_pr(&self) -> bool {
        self.avail.pr
    }

    /// Follows `view`, the thread the window shows (none on Welcome or Settings).
    pub(super) fn set_thread(&mut self, view: Option<Entity<ThreadView>>, cx: &mut Context<Self>) {
        self._sub = view.as_ref().map(|view| {
            cx.observe(view, |this, view, cx| {
                let now = avail(view.read(cx), cx);
                if now != this.avail {
                    this.avail = now;
                    cx.notify();
                }
            })
        });
        self.avail = view.map(|v| avail(v.read(cx), cx)).unwrap_or_default();
        cx.notify();
    }
}

impl BasePanel for SurfacesPanel {
    fn panel_name(&self) -> &'static str {
        "Surfaces"
    }
    fn closable(&self, _: &App) -> bool {
        false
    }
}

impl Panel for SurfacesPanel {
    fn tab_name(&self, _: &App) -> Option<gpui::SharedString> {
        Some("Open a surface".into())
    }
    // T3's "+" that opens this list.
    fn title(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::workspace::tab_context_menu::tab_title(
            cx.entity_id().into(),
            Icon::new(SkyeIcon::Plus).size_3p5(),
        )
    }
    // The tools panel's tabs open `tab_context_menu`'s menu.
    fn tab_menu(&self, _: &App) -> bool {
        true
    }
}

impl Focusable for SurfacesPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for SurfacesPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _render = crate::debug_renders::count("SurfacesPanel");
        let theme = cx.theme();
        let a = self.avail;
        let rows: [Row; 9] = [
            (
                SkyeIcon::Browser,
                "Browser",
                "B",
                true,
                "",
                Box::new(OpenBrowser),
            ),
            (
                SkyeIcon::SquareTerminal,
                "Terminal",
                "T",
                true,
                "",
                Box::new(OpenSurfaceTerminal),
            ),
            (
                SkyeIcon::Files,
                "Files",
                "F",
                a.thread,
                "Available from a thread.",
                Box::new(OpenFileTree),
            ),
            (
                SkyeIcon::Search,
                "Search",
                "/",
                a.thread && a.local,
                // Search reads this machine's folders: on another machine's thread there is none to read.
                match a.thread {
                    true => "Only this machine's folders.",
                    false => "Available from a thread.",
                },
                Box::new(SearchFiles),
            ),
            (
                SkyeIcon::FileDiff,
                "Diff",
                "D",
                a.thread,
                "Available from a thread.",
                Box::new(OpenThreadChanges),
            ),
            (
                SkyeIcon::GitPullRequest,
                "Pull request",
                "P",
                a.pr,
                "No pull request on this thread yet.",
                Box::new(OpenThreadPr),
            ),
            // No linked issues here yet: always greyed, as T3 greys what a thread doesn't have.
            (
                SkyeIcon::Link,
                "Linked items",
                "L",
                false,
                "No linked items available.",
                Box::new(gpui::NoAction),
            ),
            (
                SkyeIcon::Smartphone,
                "Device",
                "M",
                true,
                "",
                Box::new(OpenDevices),
            ),
            (
                SkyeIcon::MessagesSquare,
                "Side chat",
                "S",
                a.side_chat,
                if a.draft {
                    "Send a first message to start a side chat."
                } else {
                    "Available in a thread, not inside a side chat."
                },
                Box::new(OpenSideChat),
            ),
        ];
        let ring = theme.ring;
        let muted = theme.muted_foreground;
        let rows = rows.into_iter().map(|(icon, label, key, on, why, action)| {
            let row = ui::Pressable::new(label)
                .role(gpui::accesskit::Role::Button)
                .accessibility_label(label)
                .disabled(!on)
                .when(!on, |row| row.aria_description(why))
                .on_any_mouse_down(|_, window, _| window.prevent_default())
                .w_full()
                .justify_start()
                .min_h(gpui::px(32.))
                .py_1()
                .px_2p5()
                .gap_2p5()
                .rounded(ui::RADIUS)
                .text_size(ui::BODY)
                .border_1()
                .border_color(gpui::transparent_black())
                .keyboard_ring(move |s| s.border_color(ring))
                .child(Icon::new(icon).size_4())
                // A disabled row says why under its name: a tooltip alone hid it from a glance (#251).
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(div().truncate().child(label))
                        .when(!on, |d| {
                            d.child(
                                ui::shown_text::label(format!("surface-why:{label}"), why)
                                    // Wraps in a narrow dock, as the keys hint does, rather than cut its end.
                                    .whitespace_normal()
                                    .text_size(ui::META)
                                    .text_color(muted),
                            )
                        }),
                )
                .child(Kbd::new(gpui::Keystroke {
                    key: key.into(),
                    ..Default::default()
                }))
                .map(|row| {
                    if on {
                        row.cursor_pointer()
                            .hover(|s| s.bg(theme.accent.opacity(0.6)))
                            .on_click(move |_, window, cx| {
                                crate::workspace::dispatch(action.boxed_clone(), window, cx)
                            })
                    } else {
                        row.opacity(0.5).tooltip(ui::Tooltip::text(why))
                    }
                });
            ui::focus_scroll::track_button(label, row)
        });
        let rest = v_flex()
            .id("surfaces")
            // The keys rest here (its letters open a surface): a named group, so a screen reader says where (#185).
            .test_support()
            .role(gpui::accesskit::Role::Group)
            .aria_label("Open a surface")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .size_full()
            .items_center()
            .justify_center()
            .px_6()
            .bg(theme.background)
            .child(
                v_flex()
                    .w_full()
                    .max_w(gpui::px(320.))
                    .py_6()
                    .child(
                        div()
                            .mb_1()
                            .text_center()
                            .text_size(ui::BODY)
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .child("Open a surface"),
                    )
                    // The letters are keys of this tab only (#251).
                    .child(
                        ui::shown_text::label(
                            "surfaces-keys",
                            "Press a letter to open it while this tab has focus.",
                        )
                        // Wraps in a narrow dock: one centred line was cut at both ends.
                        .whitespace_normal()
                        .mb_3()
                        .text_center()
                        .text_size(ui::META)
                        .text_color(muted),
                    )
                    .child(v_flex().gap_0p5().children(rows)),
            );
        ui::focus_scroll::track_focused(self.focus.is_focused(window), rest)
    }
}

impl Workspace {
    /// How many tabs the right dock holds (Open a surface counts as one).
    pub(super) fn right_tab_count(&self, cx: &App) -> usize {
        let group = self
            .dock
            .read(cx)
            .tabs(crate::ui::dock::DockPlacement::Right);
        group.map_or(0, |g| g.panels.len())
    }

    pub(super) fn surface_actions(
        &self,
        el: gpui::Stateful<gpui::Div>,
        cx: &Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        // A remote thread's Changes come from its machine (R6, `open_remote_changes`); its side chats aren't offered.
        let local = !self.shows_remote_thread();
        el.on_action(cx.listener(|this, _: &OpenThreadChanges, window, cx| {
            if let Some(view) = this.current_thread() {
                this.open_changes(&view, window, cx);
            } else if let Some(view) = this.shown_remote_view() {
                this.open_remote_changes(&view, window, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &OpenSurfaceTerminal, window, cx| {
            this.new_terminal(&NewTerminal, window, cx);
            // Terminals live in the drawer: a panel left showing only this picker goes away.
            if this.right_tab_count(cx) <= 1 {
                this.hide_right(&super::layout::HideRightPanel, window, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &OpenThreadPr, window, cx| {
            let shown = this.current_thread().or_else(|| this.remote_page_thread());
            let url = shown.and_then(|v| v.read(cx).shown_pr_url(cx));
            if let Some(url) = url {
                let browser =
                    cx.new(|cx| skyelab_browser::BrowserView::new(Some(&url), window, cx));
                this.add_browser(browser, None, window, cx);
            }
        }))
        .when(local, |el| {
            el.on_action(cx.listener(|this, _: &OpenSideChat, _, cx| {
                if let Some(view) = this.current_thread() {
                    view.update(cx, |v, cx| {
                        if !v.is_side_chat() && v.thread.is_some() {
                            cx.emit(super::thread::ThreadViewEvent::Side(
                                super::side_chat::SideAsk::New(None),
                            ));
                        }
                    });
                }
            }))
        })
    }
}
