//! The center shows one page at a time, like T3's routes: Welcome, a thread (or a new-thread draft), a remote
//! thread, or the Pull requests or Issues page. Settings is a modal over it (`settings_tab.rs`). Opening a thread
//! switches the page; it never adds a tab. Thread views stay alive while another page shows, so a running agent
//! keeps running.

use super::thread::ThreadView;
use super::{
    AddProviderAccount, GoBack, GoForward, OpenBots, OpenHome, OpenSettingsSection, OpenThread,
    ShowProviderAccount, Workspace,
};
use crate::ui::dock::DockPlacement;
use gpui::{
    AnyView, App, Context, Entity, FocusHandle, Focusable, IntoElement, MouseButton,
    NavigationDirection, WeakEntity, Window, div, prelude::*,
};

/// What the center shows. Threads are weak, so history never keeps a closed view alive.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Page {
    Welcome,
    Thread(WeakEntity<ThreadView>),
    /// Another machine's thread: a `ThreadView` in remote mode, kept in its machine's tab list (`env_mode.rs`).
    RemoteThread(WeakEntity<ThreadView>),
    /// A multi-model send's threads side by side, by comparison group.
    Compare(i64),
    /// The Pull requests or Issues page.
    Github(super::gh_pages::Kind),
    /// The Bots ("Coming soon") preview page.
    Bots,
}

impl Page {
    /// A full-width page with no thread (Pull requests, Issues, Bots): no terminal drawer, tools panel or details card.
    pub(crate) fn is_full(&self) -> bool {
        matches!(self, Page::Github(_) | Page::Bots)
    }

    /// How settings.toml remembers the page: `thread:<id>`, `remote:<machine>#<id>`, `github:<page>` or `welcome`. A
    /// draft (no row yet) comes back as Welcome.
    pub(crate) fn key(&self, cx: &App) -> String {
        match self {
            Page::Github(kind) => format!("github:{}", kind.key()),
            Page::Bots => "bots".into(),
            Page::Thread(view) => view
                .upgrade()
                .and_then(|v| {
                    v.read(cx)
                        .thread
                        .as_ref()
                        .map(|t| format!("thread:{}", t.id))
                })
                .unwrap_or_else(|| "welcome".into()),
            // Another machine's thread by its machine and id there (its own id space), reopened once it is back.
            Page::RemoteThread(view) => (view.upgrade())
                .and_then(|v| {
                    let v = v.read(cx);
                    let host = v.remote_env()?.read(cx).host.clone();
                    Some(format!("remote:{host}#{}", v.remote_thread_id()?))
                })
                .unwrap_or_else(|| "welcome".into()),
            Page::Welcome | Page::Compare(_) => "welcome".into(),
        }
    }
}

/// The dock's only center panel; it hosts the current page.
pub struct Center {
    pub(super) content: AnyView,
    focus: FocusHandle,
}

impl Center {
    pub(super) fn new(content: AnyView, cx: &mut Context<Self>) -> Self {
        Self {
            content,
            focus: cx.focus_handle(),
        }
    }
}

impl Focusable for Center {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Center {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let _render = crate::debug_renders::count("Center");
        div()
            .id("center")
            .debug_selector(|| "center".into())
            .role(gpui::accesskit::Role::Main)
            .aria_label("Workspace")
            .accessibility_id("center")
            .size_full()
            // Mouse back/forward buttons, and the swipes macOS reports as those buttons.
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Back),
                |_, window, cx| crate::workspace::dispatch(Box::new(GoBack), window, cx),
            )
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Forward),
                |_, window, cx| crate::workspace::dispatch(Box::new(GoForward), window, cx),
            )
            .child(page(&self.content, window))
    }
}

/// The page, cached (the dock draws the center uncached, `center_skin.rs`) unless it is a thread: its composer's
/// caret blink would miss the cache and rebuild every timeline row, so the thread page caches its timeline itself.
fn page(content: &AnyView, window: &Window) -> gpui::AnyElement {
    if content.clone().downcast::<ThreadView>().is_ok() {
        content.clone().into_any_element()
    } else {
        crate::ui::cached_view(
            content.clone(),
            gpui::StyleRefinement::default().size_full(),
            window,
        )
    }
}

/// Each window's thread page (`None` while it shows another page), for what only the selected thread may do when
/// nothing has the focus: several shown threads (a side chat, Compare) can get a question at once.
#[derive(Default)]
pub(crate) struct ShownThread(
    pub std::collections::HashMap<gpui::WindowId, Option<gpui::EntityId>>,
);

impl gpui::Global for ShownThread {}

impl Workspace {
    pub(crate) fn current_thread(&self) -> Option<Entity<ThreadView>> {
        match &self.page {
            Page::Thread(view) => view.upgrade(),
            _ => None,
        }
    }

    /// The thread a launch "for the current thread" (a terminal, a project script, Open in editor) acts for: the shown
    /// thread or draft, or on a Compare page its first column. Never the selected project's (#66).
    pub(super) fn launch_thread(&self, cx: &App) -> Option<Entity<ThreadView>> {
        match &self.page {
            Page::Compare(group) => self.group_views(*group, cx).into_iter().next(),
            _ => self.current_thread(),
        }
    }

    /// A linked machine's thread shows in this local window: its folder is on that machine, so nothing launches here.
    pub(super) fn shows_remote_thread(&self) -> bool {
        matches!(self.page, Page::RemoteThread(_))
    }

    pub(super) fn show(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.close_settings(window, cx); // going to a page (a thread link in Settings) leaves the modal
        if page != self.page {
            if let Page::Github(kind) = &page {
                crate::analytics::open_page(match kind {
                    super::gh_pages::Kind::Prs => skyelab_core::analytics::Page::PullRequests,
                    super::gh_pages::Kind::Issues => skyelab_core::analytics::Page::Issues,
                });
            }
            self.back.push(std::mem::replace(&mut self.page, page));
            self.forward.clear();
        }
        self.apply_page(window, cx);
    }

    pub(super) fn alive(&self, page: &Page, cx: &App) -> bool {
        match page {
            Page::Welcome | Page::Bots => true,
            // Made on demand, so they can always show; but they list this machine's projects, never while another
            // machine is shown (Back, Forward, a restore).
            Page::Github(_) => true,
            Page::Thread(view) => view
                .upgrade()
                .is_some_and(|v| self.open_threads.contains(&v)),
            Page::RemoteThread(view) => view
                .upgrade()
                .is_some_and(|v| self.env.tabs.iter().any(|(t, _)| *t == v)),
            Page::Compare(group) => self.group_alive(*group, cx),
        }
    }

    pub(super) fn go_back(&mut self, _: &GoBack, window: &mut Window, cx: &mut Context<Self>) {
        while let Some(page) = self.back.pop() {
            if self.alive(&page, cx) {
                self.forward.push(std::mem::replace(&mut self.page, page));
                return self.apply_page(window, cx);
            }
        }
    }

    pub(super) fn go_forward(
        &mut self,
        _: &GoForward,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        while let Some(page) = self.forward.pop() {
            if self.alive(&page, cx) {
                self.back.push(std::mem::replace(&mut self.page, page));
                return self.apply_page(window, cx);
            }
        }
    }

    pub(super) fn apply_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.alive(&self.page, cx) {
            self.page = Page::Welcome;
        }
        if matches!(
            self.page,
            Page::Thread(_) | Page::RemoteThread(_) | Page::Compare(_)
        ) {
            self.last_home = Some(self.page.clone());
        }
        let shown = match &self.page {
            Page::Thread(view) => Some(view.entity_id()),
            _ => None,
        };
        cx.default_global::<ShownThread>()
            .0
            .insert(window.window_handle().window_id(), shown);
        let covered = self.focus_sheet(window, cx);
        let view: AnyView = match self.page.clone() {
            Page::Welcome => {
                if !covered {
                    self.welcome.read(cx).focus_handle(cx).focus(window, cx);
                }
                self.welcome.clone().into()
            }
            Page::Bots => self.bots_page(window, cx).into(),
            Page::Github(kind) => self.gh_page(kind, window, cx).into(),
            Page::Thread(view) => {
                let view = view.upgrade().expect("alive() checked it");
                view.update(cx, |v, cx| {
                    v.attach(window, cx);
                    if !covered {
                        v.focus_prompt(window, cx)
                    }
                });
                self.offer_draft_machines(&view, cx);
                self.follow_shown_thread(&view, cx);
                view.into()
            }
            Page::RemoteThread(view) => {
                let view = view.upgrade().expect("alive() checked it");
                view.update(cx, |v, cx| {
                    v.attach(window, cx);
                    if !covered {
                        v.focus_prompt(window, cx)
                    }
                });
                self.offer_draft_machines(&view, cx);
                self.follow_shown_remote(&view, cx);
                view.into()
            }
            Page::Compare(group) => self.compare_page(group, window, cx).into(),
        };
        self.sync_terminals(window, cx);
        self.sync_side_chats(window, cx);
        self.sync_subagent_panel(window, cx);
        self.load_scripts(cx); // the palette's scripts are the shown thread's project's
        self.fit_docks_to_page(window, cx);
        self.refresh_details(cx);
        self.center.update(cx, |c, cx| {
            c.content = view;
            cx.notify();
        });
        self.mark_seen(window, cx);
        self.seen_linked(cx);
        self.refresh_sidebar(cx);
        self.schedule_layout_save(window, cx);
        cx.notify();
    }

    /// A full-width page (Pull requests, Issues, Bots) has no thread for the terminal drawer or the tools panel to
    /// serve: put them away while it shows, and bring back the ones that were open when a thread page returns.
    fn fit_docks_to_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let full = self.page.is_full();
        let docks = [DockPlacement::Right, DockPlacement::Bottom];
        let open = |this: &Self, at, cx: &App| this.dock.read(cx).is_dock_open(at);
        match (full, self.page_docks) {
            (true, None) => {
                let was = (
                    open(self, DockPlacement::Right, cx),
                    open(self, DockPlacement::Bottom, cx),
                );
                self.page_docks = Some(was);
                for at in docks {
                    if open(self, at, cx) {
                        self.toggle(at, window, cx);
                    }
                }
            }
            (false, Some((right, bottom))) => {
                self.page_docks = None;
                for (at, was) in [
                    (DockPlacement::Right, right),
                    (DockPlacement::Bottom, bottom),
                ] {
                    if was && !open(self, at, cx) {
                        self.toggle(at, window, cx);
                    }
                }
            }
            _ => {}
        }
    }

    /// Drops a thread's view: its agent stops at once (the last drawn frames may hold the view a moment longer) and
    /// its row ends `stopped`. The page falls back to Welcome if it showed the thread.
    pub(crate) fn close_thread(
        &mut self,
        view: &Entity<ThreadView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        view.update(cx, |v, _| v.close());
        self.close_side_chats(view, window, cx);
        self.unshare_thread(view, cx);
        self.forget_thread(view, window, cx);
    }

    /// Stops following a closed thread's view in this window.
    pub(super) fn forget_thread(
        &mut self,
        view: &Entity<ThreadView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_threads.retain(|v| v != view);
        view.update(cx, |v, _| v.lists.remove(window.window_handle()));
        self.thread_subs.remove(&view.entity_id());
        self.waiters.retain(|_, (id, _)| *id != view.entity_id());
        self.orphan_terminals(view.entity_id(), window, cx);
        if self.page == Page::Thread(view.downgrade()) {
            self.page = Page::Welcome;
            self.apply_page(window, cx);
        }
        self.refresh_sidebar(cx);
    }

    pub(super) fn bots_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<super::bots_page::BotsPage> {
        let page = self
            .bots
            .get_or_insert_with(|| cx.new(super::bots_page::BotsPage::new))
            .clone();
        page.read(cx).focus_handle(cx).focus(window, cx);
        page
    }

    pub(super) fn open_bots(&mut self, _: &OpenBots, window: &mut Window, cx: &mut Context<Self>) {
        self.show(Page::Bots, window, cx);
    }

    pub(super) fn open_home(&mut self, _: &OpenHome, window: &mut Window, cx: &mut Context<Self>) {
        self.close_settings(window, cx);
        if !self.dock.read(cx).is_dock_open(DockPlacement::Left) {
            self.toggle(DockPlacement::Left, window, cx);
        }
        if matches!(
            self.page,
            Page::Welcome | Page::Thread(_) | Page::RemoteThread(_) | Page::Compare(_)
        ) {
            return;
        }
        let target = self
            .last_home
            .clone()
            .filter(|page| self.alive(page, cx))
            .unwrap_or(Page::Welcome);
        self.show(target, window, cx);
    }

    pub(super) fn open_settings_section(
        &mut self,
        a: &OpenSettingsSection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_settings_at(a.section, window, cx);
    }

    pub(super) fn show_provider_account(
        &mut self,
        a: &ShowProviderAccount,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_settings_at(crate::settings::Section::Accounts, window, cx);
        if let Some(s) = self.settings.clone() {
            s.update(cx, |s, cx| s.select_account(&a.id, window, cx));
        }
    }

    pub(super) fn add_provider_account(
        &mut self,
        _: &AddProviderAccount,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_settings_at(crate::settings::Section::Accounts, window, cx);
        if let Some(s) = self.settings.clone() {
            s.update(cx, |s, cx| s.open_add_dialog(window, cx));
        }
    }

    pub(super) fn restore_page(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = key.strip_prefix("thread:").and_then(|id| id.parse().ok()) {
            self.open_thread(&OpenThread { id }, window, cx);
        } else if let Some((host, id)) =
            key.strip_prefix("remote:").and_then(|k| k.rsplit_once('#'))
        {
            // That machine connects after the window opens: its thread opens once it lists it (`restore_remote`).
            if let Ok(id) = id.parse() {
                self.env.restore = Some((host.to_owned(), id));
            }
        } else if key == "bots" {
            self.show(Page::Bots, window, cx);
        } else if let Some(kind) = key
            .strip_prefix("github:")
            .and_then(super::gh_pages::Kind::parse)
        {
            self.show(Page::Github(kind), window, cx);
        }
        // An older file's `settings:<section>`: Settings is a modal now, so the window opens on Welcome.
    }
}
