//! Settings → Source control: each account's GitHub login (its own `GH_CONFIG_DIR`), used to push and open pull
//! requests from its folders, and the Codex login terminal.

use super::widgets::{path_line, section};
use super::*;
use crate::ui;
use crate::ui::{h_flex, v_flex};

impl Settings {
    /// Asks `gh` off the UI thread who is logged in to each account's GitHub config dir.
    pub fn check_gh_logins(&mut self, cx: &mut Context<Self>) {
        let dirs: Vec<(String, PathBuf)> = self
            .config
            .accounts
            .iter()
            .filter_map(|a| Some((a.id.clone(), a.gh_config_dir.clone()?)))
            .collect();
        let gh = crate::workspace::gh_bin(cx);
        let task = cx.background_spawn(async move {
            dirs.into_iter()
                .map(|(id, dir)| {
                    let login = skyelab_git::gh_login(&skyelab_git::GitHub {
                        gh: &gh,
                        config_dir: &dir,
                    });
                    (id, login.map_err(|e| e.to_string()))
                })
                .collect::<Vec<_>>()
        });
        self._gh_check = Some(cx.spawn(async move |this, cx| {
            let checked = task.await;
            let _ = this.update(cx, |this, cx| {
                this.gh_logins.clear();
                this.gh_errors.clear();
                for (id, login) in checked {
                    match login {
                        Ok(login) => {
                            this.gh_logins.insert(id, login);
                        }
                        Err(e) => {
                            this.gh_errors.insert(id, e);
                        }
                    }
                }
                cx.notify();
            });
        }));
    }

    /// Source control, with the keyboard on account `id`'s GitHub button (and scrolled to it): a folder's
    /// "Sign in to GitHub" lands on its own account, never another.
    pub(crate) fn focus_github(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.show(super::Section::SourceControl, window, cx);
        self.gh_focus.0 = Some(id.to_owned());
        self.gh_focus.1.focus(window, cx);
        cx.notify();
    }

    pub(super) fn gh_log_in(&mut self, a: &GhLogIn, window: &mut Window, cx: &mut Context<Self>) {
        let Some(account) = self
            .config
            .accounts
            .iter()
            .find(|acct| acct.id == a.id)
            .cloned()
        else {
            self.error = Some(format!("no account '{}'", a.id));
            return cx.notify();
        };
        // No GitHub folder yet: give it `~/.config/gh-<id>`, saved before the login so it lands where it's read.
        if account.gh_config_dir.is_none() {
            let Some(home) = dirs::home_dir() else {
                self.error = Some("no home folder to put a GitHub login in".into());
                return cx.notify();
            };
            let Some(gh) = skyelab_core::onboarding::default_gh_dir(&home, &account.id) else {
                self.error = Some(format!(
                    "'{}' can't name a folder: set its GitHub folder in Providers",
                    account.id
                ));
                return cx.notify();
            };
            let id = account.id.clone();
            // Only that field, on the account as the file has it now (apply re-reads it): nothing else reverts.
            let saved = self.apply(
                move |c| {
                    let mut now = c
                        .accounts
                        .iter()
                        .find(|x| x.id == id)
                        .cloned()
                        .ok_or_else(|| anyhow::anyhow!("no account '{id}'"))?;
                    if now.gh_config_dir.is_none() {
                        now.gh_config_dir = Some(gh);
                        c.update_account(now)?;
                    }
                    Ok(())
                },
                window,
                cx,
            );
            if !saved {
                return; // apply shows why
            }
        }
        let dir = self
            .config
            .accounts
            .iter()
            .find(|acct| acct.id == a.id)
            .and_then(|acct| acct.gh_config_dir.clone());
        match dir {
            Some(dir) => cx.emit(SettingsEvent::GhLogin { dir }),
            None => {
                self.error = Some(format!("set a GitHub config dir for '{}' first", a.id));
                cx.notify();
            }
        }
    }

    /// Asks for a terminal that logs account `id` in to its agent (`claude auth login` or `codex login`).
    pub(crate) fn log_in(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.config.accounts.iter().any(|a| a.id == id) {
            cx.emit(SettingsEvent::AgentLogin { id: id.to_owned() });
        } else {
            self.error = Some(format!("no account '{id}'"));
            cx.notify();
        }
    }

    pub(super) fn render_github(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let rows: Vec<_> = self
            .config
            .accounts
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let theme = cx.theme();
                let (dot, status) = match (
                    &a.gh_config_dir,
                    self.gh_logins.get(&a.id),
                    self.gh_errors.get(&a.id),
                ) {
                    (None, _, _) => (
                        theme.muted_foreground,
                        "No GitHub login yet".to_owned(),
                    ),
                    (Some(_), Some(Some(login)), _) => {
                        (theme.success, format!("Signed in as {login}"))
                    }
                    (Some(_), Some(None), _) => (theme.warning, "Not signed in".to_owned()),
                    (Some(_), None, Some(_)) => {
                        (theme.danger, "Couldn't check the login".to_owned())
                    }
                    (Some(_), None, None) => (theme.muted_foreground, "Checking…".to_owned()),
                };
                let error = self.gh_errors.get(&a.id).cloned();
                let log_in = GhLogIn { id: a.id.clone() };
                let control = {
                    let tip = match &a.gh_config_dir {
                        Some(_) => "Opens a terminal running gh auth login for this account".to_owned(),
                        None => format!(
                            "Gives this account its own GitHub folder (~/.config/gh-{}), then runs gh auth login there",
                            a.id
                        ),
                    };
                    let what = match (&a.gh_config_dir, self.gh_logins.get(&a.id)) {
                        (None, _) => "Set up",
                        // Signed in already: the button signs in again (another GitHub user).
                        (Some(_), Some(Some(_))) => "Log in again",
                        (Some(_), _) => "Log in",
                    };
                    Button::new(SharedString::from(format!("gh-login-{}", a.id)))
                        .label(what)
                        .accessibility_label(format!("GitHub {}: {}", what.to_lowercase(), a.label))
                        .tooltip(tip)
                        .small()
                        .outline()
                        .when(self.gh_focus.0.as_ref() == Some(&a.id), |b| {
                            b.track_focus(&self.gh_focus.1)
                        })
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.gh_log_in(&log_in, window, cx)
                        }))
                };
                let theme = cx.theme();
                super::widgets::row(i == 0, cx)
                    .gap_4()
                    .child(super::accounts::provider_mark(
                        a.provider,
                        ui::account_color_in(cx, &a.id),
                        cx,
                    ))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_0p5()
                            .child(
                                h_flex()
                                    .gap_2()
                                    .child(
                                        div()
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .child(a.label.clone()),
                                    )
                                    .child(
                                        h_flex()
                                            .id(SharedString::from(format!("gh-status-{}", a.id)))
                                            .gap_1p5()
                                            .text_size(ui::META)
                                            .text_color(theme.muted_foreground)
                                            .child(ui::StatusDot::new(dot))
                                            .child(status)
                                            .when_some(error, |d, e| {
                                                d.tooltip(move |window, cx| {
                                                    crate::ui::Tooltip::new(e.clone())
                                                        .build(window, cx)
                                                })
                                            }),
                                    ),
                            )
                            .children(
                                a.gh_config_dir
                                    .as_ref()
                                    .map(|dir| path_line(format!("gh-{}", a.id), dir, cx)),
                            ),
                    )
                    .child(control)
                    .into_any_element()
            })
            .collect();
        let empty = rows.is_empty().then(|| {
            super::widgets::row(true, cx)
                .justify_center()
                .py_8()
                .child(
                    ui::EmptyState::new("No accounts yet")
                        .hint("Add an account first. Each one can have its own GitHub login."),
                )
                .into_any_element()
        });
        section(
            "GitHub",
            "Pushes and pull requests from a folder use its account's own gh login, never another's.",
            rows.into_iter().chain(empty),
            cx,
        )
        .into_any_element()
    }
}
