//! The details card's version control rows, Lineage and Pull request sections.

use super::super::OpenThread;
use super::super::thread::{ChildLink, ThreadView};
use super::super::thread::{GitAction, ThreadViewEvent};
use super::super::thread_worktree::{DiscardWorktree, OpenChanges, OpenWorktreeTerminal};
use super::card::{branch_row, chevron, row};
use super::{On, Page, is_running};
use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::ui::SkyeIcon;
use crate::ui::TestSupportExt as _;
use crate::ui::{self, TextField};
use crate::ui::{TextInput, TextInputEvent};
use crate::ui::{h_flex, v_flex};
use gpui::Focusable as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, FontWeight, SharedString, Window, div, prelude::*,
};

impl ThreadView {
    pub(super) fn render_git_rows(&self, on: &On, cx: &App) -> Option<AnyElement> {
        let theme = cx.theme();
        let thread = self.thread.as_ref();
        let worktree_branch =
            thread.and_then(|t| t.worktree_path.as_ref().and(t.worktree_branch.clone()));
        let picker = self.branch_picker.read(cx);
        let repo = worktree_branch.is_some()
            || !(picker.branches.local.is_empty() && picker.branches.current.is_none());
        if !repo {
            return None;
        }
        let picks_base = thread.is_none() && self.wt.use_worktree;
        let sync = self.sync_label().map(|s| {
            div()
                .id("details-sync")
                .flex_shrink_0()
                .text_size(ui::META)
                .text_color(theme.muted_foreground)
                .child(s)
        });
        let branch_row = match worktree_branch {
            // A worktree thread's branch is its own; it doesn't switch.
            Some(branch) => {
                let shown = self.composer.footer.branch.as_deref();
                branch_row(
                    "details-branch",
                    super::worktree_branch_label(branch, shown),
                    theme,
                )
                .role(gpui::accesskit::Role::Group)
                .children(sync)
                .cursor_default()
            }
            None => {
                let picker = self.branch_picker.clone();
                branch_row(
                    "details-branch",
                    self.details_branch_label(picks_base, cx),
                    theme,
                )
                .children(sync)
                .child(chevron(SkyeIcon::ChevronDown, theme))
                .debug_selector(|| "details-branch".into())
                .on_click(on.click(move |_, window, cx| {
                    picker.update(cx, |p, cx| p.open_focused(window, cx));
                    cx.notify();
                }))
            }
        };
        let base = thread
            .and_then(|t| t.worktree_base.as_deref())
            .map_or("HEAD".to_owned(), |b| b.chars().take(7).collect());
        let stat = self.details.stat.map(|(added, removed)| {
            h_flex()
                .flex_shrink_0()
                .gap_1p5()
                .font_family(theme.mono_font_family.clone())
                .text_size(ui::META)
                .child(
                    div()
                        .text_color(ui::count_ink(theme, added, theme.success))
                        .child(format!("+{added}")),
                )
                .child(
                    div()
                        .text_color(ui::count_ink(theme, removed, theme.danger))
                        .child(format!("−{removed}")),
                )
        });
        let has_worktree = thread.is_some_and(|t| t.worktree_path.is_some());
        Some(
            v_flex()
                .child(branch_row)
                .children(self.render_sync_rows(on, cx))
                .child(
                    row(
                        "details-commit",
                        SkyeIcon::CloudUpload,
                        "Commit & push",
                        theme,
                    )
                    .child(chevron(SkyeIcon::ChevronRight, theme))
                    .on_click(on.click(|this, _, cx| this.open_git_menu(cx))),
                )
                .child(
                    row(
                        "details-changes",
                        SkyeIcon::FileDiff,
                        format!("Changes vs {base}"),
                        theme,
                    )
                    .children(stat)
                    .on_click(on.click(|this, window, cx| {
                        this.details_home(cx);
                        this.open_changes(&OpenChanges, window, cx);
                    })),
                )
                .when(has_worktree, |v| {
                    v.child(
                        row(
                            "details-worktree-terminal",
                            SkyeIcon::SquareTerminal,
                            "Open terminal here",
                            theme,
                        )
                        .on_click(on.click(|this, window, cx| {
                            this.details_home(cx);
                            this.open_worktree_terminal(&OpenWorktreeTerminal, window, cx);
                        })),
                    )
                    .child(
                        row(
                            "details-discard-worktree",
                            SkyeIcon::Trash,
                            "Discard worktree",
                            theme,
                        )
                        .on_click(on.click(|this, window, cx| {
                            this.details_home(cx);
                            // The confirm shows above the composer, where the card would cover it.
                            crate::workspace::dispatch(
                                Box::new(super::super::layout::ToggleThreadDetails),
                                window,
                                cx,
                            );
                            this.discard_worktree(&DiscardWorktree, window, cx);
                        })),
                    )
                })
                .into_any_element(),
        )
    }

    /// Where this thread came from: its fork or hand-off source.
    pub(super) fn render_lineage(&self, on: &On, cx: &App) -> Option<(SharedString, AnyElement)> {
        let (id, label) = self.composer.extras.forked_from.clone()?;
        let row = row("details-source", SkyeIcon::GitBranch, label, cx.theme()).on_click(on.click(
            move |this, window, cx| {
                this.details_home(cx);
                crate::workspace::dispatch(Box::new(OpenThread { id }), window, cx);
            },
        ));
        Some(("Lineage".into(), row.into_any_element()))
    }

    /// The threads this one spawned, here and on other machines: running ones first, titled with how many run.
    pub(super) fn render_subagents(&self, on: &On, cx: &App) -> Option<(SharedString, AnyElement)> {
        if self.children.is_empty() && self.details.remote.is_empty() {
            return None;
        }
        let (running, ended): (Vec<&ChildLink>, Vec<&ChildLink>) =
            self.children.iter().partition(|c| is_running(c.status));
        let body = v_flex()
            .children(running.into_iter().map(|c| self.agent_row(c, on, cx)))
            .children(self.remote_rows(on, cx))
            .children(ended.into_iter().map(|c| self.agent_row(c, on, cx)));
        Some((
            super::subagents_title(&self.children).into(),
            body.into_any_element(),
        ))
    }

    /// The Commit & push menu, and who it pushes as (read from the account's `gh` now, off the UI thread).
    pub(in crate::workspace) fn open_git_menu(&mut self, cx: &mut Context<Self>) {
        self.details.page = Page::Git;
        self.details.gh_login = None;
        self.details.gh_signed_out = false;
        let (dir, config) = (self.cwd.clone(), self.config.clone());
        let account = self.thread.as_ref().map(|t| t.account_id.clone());
        let accounts_file = cx
            .try_global::<super::super::AccountsFile>()
            .map(|f| f.0.clone());
        let gh_bin = super::super::gh_bin(cx);
        // `Ok(None)`: the folder's own account has no GitHub login (no folder for it, or nobody in it).
        let task = cx.background_spawn(async move {
            // Push's own checks, against accounts.toml as saved now: a rebind since the thread started refuses.
            let account = account.ok_or("send a prompt first: the thread has no account yet")?;
            let config = super::super::accounts_now(accounts_file.as_deref(), &config);
            super::super::worktree::push_account(&config, &dir, &account)
                .map_err(|e| format!("{e:#}"))?;
            let Some(gh_dir) = (config.accounts.iter())
                .find(|a| a.id == account)
                .and_then(|a| a.gh_config_dir.clone())
            else {
                return Ok(None);
            };
            skyelab_git::gh_login(&skyelab_git::GitHub {
                gh: &gh_bin,
                config_dir: &gh_dir,
            })
            .map_err(|e| format!("{e:#}"))
        });
        self.details._gh = Some(cx.spawn(async move |this, cx| {
            let (login, out) = match task.await {
                Ok(Some(login)) => (format!("Pushes as @{login}"), false),
                Ok(None) => (skyelab_core::GITHUB_SIGNED_OUT.to_owned(), true),
                Err(e) => (e, false),
            };
            let _ = this.update(cx, |this, cx| {
                this.details.gh_login = Some(login.into());
                this.details.gh_signed_out = out;
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// T3's GitActionsControl as a page: Commit, Commit & push, Push, Pull, then Open PR (View PR once there is one). Each
    /// runs in the Changes tab, where its message and result show.
    pub(super) fn render_git_menu(&self, on: &On, cx: &App) -> Vec<AnyElement> {
        let theme = cx.theme();
        let login = self
            .details
            .gh_login
            .clone()
            .unwrap_or_else(|| "Checking the GitHub login…".into());
        let out = self.details.gh_signed_out;
        let action = |id: &'static str, icon: SkyeIcon, label: &'static str, a: GitAction| {
            row(id, icon, label, theme)
                .test_support()
                .on_click(on.click(move |this, _, cx| {
                    this.details_home(cx);
                    cx.emit(ThreadViewEvent::Git(a));
                }))
                .into_any_element()
        };
        // Needs the account's GitHub login: inert until it signs in, saying why.
        let github = |id: &'static str, icon: SkyeIcon, label: &'static str, a: GitAction| {
            if !out {
                return action(id, icon, label, a);
            }
            let why = super::super::changes_signin::WHY;
            ui::a11y_disabled(
                row(id, icon, label, theme)
                    .opacity(0.5)
                    .cursor_default()
                    .aria_description(why)
                    .tooltip(move |window, cx| ui::Tooltip::new(why).build(window, cx))
                    .on_click(|_, _, cx| cx.stop_propagation()),
                true,
            )
            .test_support()
            .into_any_element()
        };
        let pr = match self.thread.as_ref().and_then(|t| t.pr_url.clone()) {
            Some(url) => row(
                "details-git-view-pr",
                SkyeIcon::ExternalLink,
                "View PR",
                theme,
            )
            .on_click(move |_, _, cx| {
                if super::super::thread_render::opens_in_browser(&url) {
                    cx.open_url(&url);
                }
            })
            .into_any_element(),
            None => github(
                "details-git-open-pr",
                SkyeIcon::GitPullRequest,
                "Open PR",
                GitAction::OpenPr,
            ),
        };
        let account = self.thread.as_ref().map(|t| t.account_id.clone());
        let sign_in = account.filter(|_| out).map(|id| {
            row(
                "details-git-sign-in",
                SkyeIcon::Github,
                "Sign in to GitHub",
                theme,
            )
            .test_support()
            .child(chevron(SkyeIcon::ChevronRight, theme))
            .on_click(move |_, window, cx| {
                let id = id.clone();
                crate::workspace::dispatch(Box::new(super::super::SignInGitHub { id }), window, cx);
            })
            .into_any_element()
        });
        let mut rows = vec![
            div()
                .id("details-git-login")
                .test_support()
                .role(gpui::accesskit::Role::Label)
                .aria_label(login.clone())
                .px_2p5()
                .py_1()
                .text_size(ui::META)
                .text_color(theme.muted_foreground)
                .child(login)
                .into_any_element(),
            action(
                "details-git-commit",
                SkyeIcon::GitCommitVertical,
                "Commit",
                GitAction::Commit,
            ),
            github(
                "details-git-commit-push",
                SkyeIcon::CloudUpload,
                "Commit & push",
                GitAction::CommitPush,
            ),
            github(
                "details-git-push",
                SkyeIcon::ArrowUp,
                "Push",
                GitAction::Push,
            ),
            github(
                "details-git-pull",
                SkyeIcon::ArrowDown,
                "Pull",
                GitAction::Pull,
            ),
            pr,
        ];
        rows.splice(1..1, sign_in);
        rows
    }

    pub(super) fn open_link_pr(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = match &self.details.pr_input {
            Some(input) => input.clone(),
            None => {
                let input = cx.new(|cx| {
                    TextInput::new(window, cx).placeholder("https://github.com/owner/repo/pull/123")
                });
                cx.subscribe_in(&input, window, |this, _, e: &TextInputEvent, window, cx| {
                    if let TextInputEvent::PressEnter { .. } = e {
                        this.link_pr(window, cx);
                    }
                })
                .detach();
                self.details.pr_input = Some(input.clone());
                input
            }
        };
        self.details.pr_error = None;
        self.details.page = Page::LinkPr;
        input.read(cx).focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    /// Keeps the typed link as the thread's PR when it is a GitHub pull request URL.
    pub(super) fn link_pr(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(input), Some(id)) = (&self.details.pr_input, self.thread.as_ref().map(|t| t.id))
        else {
            return;
        };
        let typed = input.read(cx).value().to_string();
        let Some(url) = skyelab_core::github_pr_url(&typed) else {
            self.details.pr_error = Some(
                "Paste a GitHub pull request link: https://github.com/owner/repo/pull/123".into(),
            );
            cx.notify();
            return;
        };
        let store = self.backend.store.clone();
        let link = url.clone();
        let saved = cx.background_spawn(async move {
            super::super::lock(&store).and_then(|s| s.set_thread_pr_url(id, Some(&link)))
        });
        let input = input.clone();
        cx.spawn_in(window, async move |this, cx| {
            let saved = saved.await;
            let _ = this.update_in(cx, |this, window, cx| match saved {
                Err(e) => {
                    this.details.pr_error = Some(format!("Couldn't save the link: {e:#}").into());
                    cx.notify();
                }
                Ok(()) => {
                    input.update(cx, |s, cx| s.set_value("", window, cx));
                    this.set_pr_url(Some(url), cx);
                    this.details_home(cx);
                }
            });
        })
        .detach(); // one short write; `this` is weak
    }

    pub(super) fn render_link_pr(&self, on: &On, cx: &App) -> Vec<AnyElement> {
        let theme = cx.theme();
        let Some(input) = &self.details.pr_input else {
            return Vec::new();
        };
        vec![
            h_flex()
                .px_2p5()
                .py_1()
                .gap_2()
                .child(
                    div().flex_1().min_w_0().child(
                        TextField::new(input)
                            .small()
                            .accessibility_label("Pull request link"),
                    ),
                )
                .child(
                    Button::new("details-link-pr-save")
                        .small()
                        .primary()
                        .label("Link")
                        .on_click(on.click(|this, window, cx| this.link_pr(window, cx))),
                )
                .into_any_element(),
        ]
        .into_iter()
        .chain(self.details.pr_error.clone().map(|e| {
            div()
                .id("details-link-pr-error")
                .px_2p5()
                .py_1()
                .text_size(ui::META)
                .text_color(ui::ink(theme, theme.danger))
                .child(e)
                .into_any_element()
        }))
        .collect()
    }

    /// A delegated thread: its status dot, title, and how long it has run (or how it ended); opens it.
    pub(super) fn agent_row(&self, c: &ChildLink, on: &On, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let trailing = super::lineage_trailing(c, ui::now_ms());
        let id = c.id;
        h_flex()
            .id(SharedString::from(format!("details-agent-{id}")))
            .test_support()
            .role(gpui::accesskit::Role::Button)
            .aria_label(format!("{}, {trailing}", c.title))
            // A long title wraps to a second line (#104); past that it's cut, and the tooltip has it whole.
            .tooltip(ui::Tooltip::text(c.title.clone()))
            .min_h(ui::ROW_H)
            .py_1()
            .px_2p5()
            .gap_2p5()
            .rounded(ui::RADIUS)
            .cursor_pointer()
            .hover(|s| s.bg(theme.accent))
            .text_size(ui::CODE)
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.foreground.opacity(0.8))
            .child(
                div()
                    .size_4()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(ui::StatusDot::new(c.status.color(theme))),
            )
            .child(
                crate::workspace::shown_text::label(
                    format!("details-agent-title-{id}"),
                    c.title.clone(),
                )
                .flex_1()
                .min_w_0()
                .whitespace_normal()
                .line_clamp(2)
                .text_ellipsis(),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .text_size(ui::META)
                    .text_color(theme.muted_foreground)
                    .child(trailing),
            )
            .on_click(on.click(move |this, window, cx| {
                this.details_home(cx);
                crate::workspace::dispatch(Box::new(OpenThread { id }), window, cx);
            }))
            .into_any_element()
    }
}
