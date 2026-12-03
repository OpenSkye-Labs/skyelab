//! The Settings modal: opening and closing it, and what its events do (login terminals, saved accounts).

use super::*;
use crate::ui::TestSupportExt as _;
use gpui::AnimationExt as _;

mod utility;
pub(super) use utility::Utility;

impl Workspace {
    /// ⌘, and every other "open settings" path: the modal, on the section it showed last.
    pub(super) fn open_settings(
        &mut self,
        _: &OpenSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let section = self.ensure_settings(window, cx).read(cx).section;
        self.open_settings_at(section, window, cx);
    }

    pub(super) fn sign_in_github(
        &mut self,
        a: &super::SignInGitHub,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_settings_at(crate::settings::Section::SourceControl, window, cx);
        let settings = self.ensure_settings(window, cx);
        settings.update(cx, |s, cx| s.focus_github(&a.id, window, cx));
    }

    /// Shows Settings as a modal over this window (T3's `AppRouteModal`) on `section`, or moves an open one there.
    /// One per window: each window's workspace has its own Settings view, drawn by [`Self::settings_modal`].
    pub(super) fn open_settings_at(
        &mut self,
        section: crate::settings::Section,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_env_menu(window, cx);
        if self.utility_modal.is_some() {
            self.close_settings(window, cx);
        }
        let settings = self.ensure_settings(window, cx);
        if !self.settings_open {
            // Local projects only: a remote's folders are another machine's, and its menu can't open this page.
            let projects = if self.is_remote() {
                Vec::new()
            } else {
                self.projects
                    .iter()
                    .map(|p| (p.name.clone().into(), p.path.clone()))
                    .collect()
            };
            // Before set_config, whose binding notes read them.
            settings.update(cx, |s, _| s.projects = projects);
            // The view lives all session: show the file as it is now (an edit elsewhere, a login since).
            self.reload_accounts();
            self.push_config(cx);
            if self.load_error.is_none() {
                let config = self.config.clone();
                settings.update(cx, |s, cx| s.set_config(config, window, cx));
            }
            self.refresh_logins(cx);
            let back = window.focused(cx);
            settings.update(cx, |s, cx| {
                s.return_focus = back;
                s.set_scope(None, window, cx);
                // T3: each open starts with an empty search, never a leftover one beside another page.
                s.search_input
                    .update(cx, |i, cx| i.set_value("", window, cx));
            });
            self.settings_open = true;
            crate::ui::tooltip::modal_shown(true, window, cx);
        }
        settings.update(cx, |s, cx| s.show(section, window, cx));
        settings.read(cx).focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    /// Closes the Settings modal (Esc, the backdrop, ×, or moving to another page) and gives the focus back.
    pub(crate) fn close_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let inside = self
            .utility_focus(cx)
            .is_some_and(|f| f.contains_focused(window, cx));
        if let Some((kind, back)) = self.utility_modal.take() {
            if kind == Utility::Scheduled
                && let Some(page) = &self.scheduled
            {
                page.update(cx, |p, cx| p.cancel(cx));
            }
            crate::ui::tooltip::modal_shown(false, window, cx);
            if inside || window.focused(cx).is_none() {
                if let Some(back) = back {
                    back.focus(window, cx);
                } else {
                    self.rehome_focus(window, cx);
                }
            }
            cx.notify();
            return;
        }
        if !self.settings_open {
            return;
        }
        self.settings_open = false;
        crate::ui::tooltip::modal_shown(false, window, cx);
        let Some(settings) = self.settings.clone() else {
            return cx.notify();
        };
        let back = settings.update(cx, |s, _| s.return_focus.take());
        // Closed because something else took the focus (the palette, F6): that keeps it.
        let inside = settings
            .read(cx)
            .focus_handle(cx)
            .contains_focused(window, cx);
        if inside || window.focused(cx).is_none() {
            match back {
                Some(f) => f.focus(window, cx),
                None => self.rehome_focus(window, cx),
            }
        }
        cx.notify();
    }

    /// Draws the active workspace modal over the full viewport. A kit dialog above it hides it from accessibility.
    pub(super) fn settings_modal(
        &self,
        under_dialog: bool,
        window: &Window,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let utility = self.utility();
        let content: gpui::AnyView = match utility {
            Some(Utility::Usage) => self.usage.clone()?.into(),
            Some(Utility::Scheduled) => self.scheduled.clone()?.into(),
            None => self.settings.clone().filter(|_| self.settings_open)?.into(),
        };
        let size = window.viewport_size();
        let theme = cx.theme();
        let dark = theme.is_dark();
        let border = if dark { theme.input } else { theme.border };
        Some(
            gpui::deferred(crate::ui::a11y_hidden(
                "workspace-under-dialog",
                under_dialog,
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .id("settings-backdrop")
                            .role(gpui::accesskit::Role::Button)
                            .aria_label("Dismiss dialog")
                            .test_support()
                            .debug_selector(|| "settings-backdrop".into())
                            .absolute()
                            .inset_0()
                            .bg(theme.overlay)
                            .occlude()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.close_settings(window, cx);
                            }))
                            .with_animation(
                                "settings-backdrop-in",
                                gpui::Animation::new(crate::ui::motion::FADE_FAST)
                                    .with_easing(crate::ui::motion::ease_out_quad),
                                |el, t| el.opacity(t),
                            ),
                    )
                    .child(
                        div()
                            .id("workspace-modal-surface")
                            .w(if utility.is_some() {
                                (size.width
                                    - if size.width < px(840.) {
                                        px(32.)
                                    } else {
                                        px(64.)
                                    })
                                .min(px(1120.))
                            } else {
                                (size.width - px(80.)).min(px(1180.))
                            })
                            .h(if utility.is_some() {
                                (size.height * 0.85)
                                    .min(size.height - px(64.))
                                    .min(px(880.))
                            } else {
                                (size.height - px(80.)).min(px(900.))
                            })
                            .rounded(crate::ui::RADIUS_XL)
                            .border_1()
                            .border_color(border)
                            .overflow_hidden()
                            .occlude()
                            .child(content)
                            .with_animation(
                                "settings-modal-in",
                                gpui::Animation::new(crate::ui::motion::FADE)
                                    .with_easing(crate::ui::motion::ease_out_quad),
                                move |el, t| {
                                    el.opacity(t)
                                        .shadow(crate::ui::motion::overlay_shadow(t * t * t, dark))
                                },
                            ),
                    ),
            ))
            .with_priority(2),
        )
    }

    /// Re-reads the Usage page's numbers; called whenever Usage is shown.
    pub(super) fn reload_usage(&mut self, cx: &mut Context<Self>) {
        let page = self.usage.clone();
        if let Some(page) = page {
            let (store, config) = (self.backend.store.clone(), self.config.clone());
            let errors = super::usage_poll::errors(cx);
            page.update(cx, |p, cx| p.reload(store, &config, errors, cx));
        }
    }

    /// The Settings view, created on first use with the accounts as they are on disk now.
    pub(super) fn ensure_settings(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<Settings> {
        if let Some(settings) = &self.settings {
            return settings.clone();
        }
        self.reload_accounts();
        self.push_config(cx); // orchestration and open threads check against what's on disk now
        let (path, config, error) = (
            self.accounts_path.clone(),
            self.config.clone(),
            self.load_error.clone(),
        );
        let remote = self.remote_panel(cx);
        let sharing = self.sharing();
        let machines = self
            .env_picker()
            .map(|p| cx.new(|cx| machines_page::MachinesPage::new(p, sharing, cx)));
        let rows = self.delegation_rows();
        let waiting = self.waiting_rows(cx);
        if let Some(page) = &machines {
            page.update(cx, |p, cx| {
                p.set_delegation(rows, cx);
                p.set_waiting(waiting, cx);
            });
        }
        let store = self.backend.store.clone();
        let rules = cx.new(|cx| super::ProjectRulesPage::new(store, cx));
        let settings = cx.new(|cx| {
            let mut s = Settings::new(path, config, error, window, cx);
            s.remote = remote;
            s.machines = machines;
            s.rules = Some(rules);
            s
        });
        // Settings keeps its own copy and saves to disk, so re-read the file whenever it changes.
        self._settings_saved = Some(cx.observe(&settings, |this, _, cx| {
            this.reload_accounts();
            this.push_config(cx);
            this.refresh_logins(cx); // an account added or its folder changed; cached answers aren't asked again
            if this.utility() == Some(Utility::Usage) {
                this.reload_usage(cx);
            }
            cx.notify();
            // Every window binds folders from the same file.
            this.each_other_window(cx, |ws, cx| {
                ws.reload_accounts();
                ws.push_config(cx);
                cx.notify();
            });
        }));
        self._settings_events = Some(cx.subscribe_in(
            &settings,
            window,
            |this, _, e: &SettingsEvent, window, cx| {
                let (opened, dir) = match e {
                    SettingsEvent::OpenKeysFile { path } => {
                        return this.open_keys_file(path, window, cx);
                    }
                    SettingsEvent::Closed => {
                        if this.settings_open {
                            this.close_settings(window, cx);
                        }
                        return;
                    }
                    SettingsEvent::ImportT3 => {
                        this.close_settings(window, cx);
                        return this.open_t3_import(window, cx);
                    }
                    SettingsEvent::GhLogin { dir } => (gh_login_options(&gh_bin(cx), dir), dir),
                    SettingsEvent::AgentLogin { id } => {
                        return this.log_in_account(&LogInAccount { id: id.clone() }, window, cx);
                    }
                };
                // The login terminal opens in the bottom dock, under the modal: close it so the terminal shows.
                this.close_settings(window, cx);
                // The tab names the account being logged in to, not the folder it starts in.
                let account = this
                    .config
                    .accounts
                    .iter()
                    .find(|a| a.gh_config_dir.as_deref() == Some(dir.as_path()));
                let account = account.cloned();
                let opened = opened.and_then(|o| this.add_login_terminal(o, account, window, cx));
                if let Err(e) = opened {
                    eprintln!("failed to open the login terminal: {e:#}");
                }
            },
        ));
        self.settings = Some(settings.clone());
        settings
    }

    /// Opens a terminal tab that logs account `a.id` in to its agent, under that account's own config dir.
    pub(super) fn log_in_account(
        &mut self,
        a: &LogInAccount,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(account) = self.config.accounts.iter().find(|x| x.id == a.id).cloned() else {
            eprintln!("no account '{}' to log in", a.id);
            return;
        };
        let bin = match account.provider {
            skyelab_core::Provider::Claude => self.backend.claude_bin.clone(),
            skyelab_core::Provider::Codex => github::codex_bin(cx),
            skyelab_core::Provider::Cursor => github::cursor_bin(cx),
            skyelab_core::Provider::Antigravity => github::antigravity_bin(cx),
        };
        let options =
            github::agent_login_options(&bin, github::login_args(account.provider), &account);
        // The login terminal opens in the bottom dock, under the modal: close it so the terminal shows.
        self.close_settings(window, cx);
        if let Err(e) = options.and_then(|o| self.add_login_terminal(o, Some(account), window, cx))
        {
            eprintln!("failed to open the login terminal: {e:#}");
        }
    }

    pub(super) fn reload_accounts(&mut self) {
        let Some(path) = &self.accounts_path else {
            return;
        };
        match AccountsConfig::load(path) {
            Ok(config) => {
                (self.config, self.load_error) = (config, None);
                self.account = account_label(&self.config, &self.folder);
                self.account_id = self.config.resolve(&self.folder).map(|a| a.id.clone());
            }
            Err(e) => {
                self.load_error = Some(format!("{e:#}"));
                // A broken file binds nothing we can trust: terminals and threads then ask, too.
                self.config = AccountsConfig::default();
                self.account = None;
                self.account_id = None;
            }
        }
    }
}
