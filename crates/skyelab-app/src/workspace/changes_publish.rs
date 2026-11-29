//! The Changes tab's Commit / Push / Pull / Open PR. Each runs only while the folder still resolves to the
//! thread's recorded account; Push, Pull and Open PR also need that account's GitHub login.

use super::changes::ChangesView;
use super::changes_generate::Gen;
use super::changes_hooks::{hook_env, hooks_note};
use super::changes_ticks::{commit_label, tracked, untracked_note};
use super::thread::GitAction;
use super::worktree::push_account;
use super::{SharedStore, lock};
use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::ui::TextField;
use crate::ui::{h_flex, v_flex};
use anyhow::{Context as _, Result, bail};
use gpui::Focusable as _;
use gpui::{AnyElement, App, Context, Window, div, prelude::*};
use skyelab_core::AccountsConfig;
use skyelab_git::GitHub;
use std::path::PathBuf;

/// What an action runs against, read from the thread at click time.
pub(super) struct Target {
    pub(super) dir: PathBuf,
    pub(super) config: AccountsConfig,
    pub(super) account_id: String,
    pub(super) thread_id: i64,
    pub(super) store: SharedStore,
    /// The account's `GH_CONFIG_DIR`, when the action needs GitHub.
    gh_dir: Option<PathBuf>,
}

impl ChangesView {
    pub(super) fn target(&self, cx: &App) -> Result<Target> {
        let view = self
            .thread
            .as_ref()
            .and_then(|t| t.upgrade())
            .context("the thread's tab is closed")?;
        let view = view.read(cx);
        let row = view
            .thread
            .as_ref()
            .context("send a prompt first: the thread has no account yet")?;
        if row.cwd != self.dir {
            bail!(
                "this tab shows {}, but the thread runs in {}; open Changes from the thread again",
                self.dir.display(),
                row.cwd.display()
            );
        }
        // The account checks run when the action does, against accounts.toml as saved then (`run`).
        Ok(Target {
            dir: self.dir.clone(),
            config: view.config.clone(),
            account_id: row.account_id.clone(),
            thread_id: row.id,
            store: view.backend.store.clone(),
            gh_dir: None,
        })
    }

    /// Checks the account, runs `work` off the UI thread, then `done` with its note (or shows the error).
    fn run(
        &mut self,
        github: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
        work: impl FnOnce(&Target, Option<GitHub>) -> Result<String> + Send + 'static,
        done: impl FnOnce(&mut Self, String, &mut Window, &mut Context<Self>) + 'static,
    ) {
        if self.busy {
            return;
        }
        self.publish_note = None;
        let target = match self.target(cx) {
            Ok(t) => t,
            Err(e) => {
                self.publish_error = Some(format!("{e:#}").into());
                cx.notify();
                return;
            }
        };
        let gh_bin = super::gh_bin(cx);
        let accounts_file = cx.try_global::<super::AccountsFile>().map(|f| f.0.clone());
        self.busy = true;
        self.publish_error = None;
        cx.notify();
        let task = cx.background_spawn(async move {
            let mut target = target;
            // The binding as saved right now, like an agent launch: an outside edit may have moved the folder.
            target.config = super::accounts_now(accounts_file.as_deref(), &target.config);
            push_account(&target.config, &target.dir, &target.account_id)?;
            if github {
                target.gh_dir = Some(target.config.github_config_dir(&target.dir)?);
            }
            let gh = target.gh_dir.as_deref().map(|config_dir| GitHub {
                gh: &gh_bin,
                config_dir,
            });
            work(&target, gh)
        });
        self._publish = Some(cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.busy = false;
                match result {
                    Ok(note) => done(this, note, window, cx),
                    Err(e) => this.publish_error = Some(format!("{e:#}").into()),
                }
                this.refresh(cx);
                cx.notify();
            });
        }));
    }

    /// An action from the details card's Commit & push menu: the same buttons, with their refusals. Commit and Open
    /// PR need the text this tab holds, so with it empty they point at the field instead.
    pub(super) fn run_git(
        &mut self,
        action: GitAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (text, focus, empty) = match action {
            GitAction::Push => return self.push(window, cx),
            GitAction::Pull => return self.pull(window, cx),
            GitAction::Commit | GitAction::CommitPush => {
                let f = self.commit_message.read(cx);
                (
                    f.value(),
                    f.focus_handle(cx),
                    "Write a commit message, then commit.",
                )
            }
            GitAction::OpenPr => {
                let f = self.pr_title.read(cx);
                (
                    f.value(),
                    f.focus_handle(cx),
                    "Write a PR title, then open it.",
                )
            }
        };
        if text.trim().is_empty() {
            // The fields live on the working tree's form; Open PR's show only once asked for.
            self.set_scope(super::changes_model::Scope::Working, cx);
            if action == GitAction::OpenPr {
                self.pr_form = true;
                if super::thread_extras::prefs::get(cx).generate_git_text {
                    // As T3: the title and body are written for you, here to read and edit before Open PR.
                    focus.focus(window, cx);
                    return self.generate(Gen::Pr, window, cx);
                }
            }
            self.publish_note = None;
            self.publish_error = Some(empty.into());
            focus.focus(window, cx);
            cx.notify();
            return;
        }
        match action {
            GitAction::OpenPr => self.open_pr(window, cx),
            a => self.commit_then(a == GitAction::CommitPush, window, cx),
        }
    }

    pub(super) fn commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.commit_then(false, window, cx)
    }

    /// Commits, then pushes when `push` and the commit worked.
    fn commit_then(&mut self, push: bool, window: &mut Window, cx: &mut Context<Self>) {
        let message = self.commit_message.read(cx).value().to_string();
        let (nothing, tree) = self
            .changes
            .as_ref()
            .map(|c| (self.selected.is_empty() && tracked(c) == 0, c.tree.clone()))
            .unwrap_or((true, None));
        let paths = self.picked_paths().filter(|_| !nothing);
        // Nothing ticked with untracked files around: an explicit list of the tracked ones, which git can't use to
        // conclude a merge (`commit` refuses it).
        let tracked_only =
            self.selected.is_empty() && paths.as_ref().is_some_and(|p| !p.is_empty());
        self.run(
            false,
            window,
            cx,
            move |t, _| {
                let paths = paths.context("nothing to commit: tick the files to commit")?;
                if tracked_only && let Some(op) = skyelab_git::operation_in_progress(&t.dir)? {
                    bail!(
                        "a {op} is in progress, and Commit leaves untracked files out, which can't conclude it: \
                         move or ignore the untracked files (or commit in a terminal), then commit"
                    );
                }
                let tree = tree.context(
                    "the files were changing while the Changes tab loaded; refresh it, then commit",
                )?;
                let (env, hooks) = hook_env(&t.config, &t.dir)?;
                let sha = skyelab_git::commit(
                    &t.dir,
                    &message,
                    &paths,
                    &env,
                    hooks == Some(true),
                    Some(&tree),
                )?;
                Ok(hooks_note(
                    format!("Committed {}", sha.get(..8).unwrap_or(&sha)),
                    hooks,
                ))
            },
            move |this, note, window, cx| {
                this.publish_note = Some(note.into());
                this.selected.clear();
                this.auto_ticks = true;
                this.commit_message
                    .update(cx, |s, cx| s.set_value("", window, cx));
                if push {
                    this.push(window, cx);
                }
            },
        );
    }

    /// The ticked files' paths. A ticked rename takes its old path along, so the deletion lands in the same commit.
    /// Nothing ticked is the tracked changes: every change (empty paths, which `commit` only does while the tree is
    /// exactly the one shown) when nothing is untracked, else each tracked path, so no untracked file goes in unticked.
    /// `None` when only untracked files changed: empty paths would mean every file.
    pub(super) fn picked_paths(&self) -> Option<Vec<PathBuf>> {
        let c = self.changes.as_ref()?;
        if self.selected.is_empty() {
            return match (tracked(c), c.untracked.is_empty()) {
                (_, true) => Some(Vec::new()),
                (0, false) => None,
                (_, false) => Some(c.pending.difference(&c.untracked).cloned().collect()),
            };
        }
        Some(
            c.files
                .iter()
                .filter(|f| self.selected.contains(&f.path))
                .flat_map(|f| std::iter::once(f.path.clone()).chain(f.old_path.clone()))
                .collect(),
        )
    }

    /// A tick the user changed: the ticks stop following the thread's files until the next commit.
    pub(super) fn toggle_tick(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.auto_ticks = false;
        if !self.selected.remove(&path) {
            self.selected.insert(path);
        }
        cx.notify();
    }

    pub(super) fn commit_button_label(&self) -> String {
        match &self.changes {
            None if self.error.is_none() => "Loading…".to_string(),
            None => commit_label(0, 0, 0),
            Some(c) => commit_label(self.selected.len(), tracked(c), c.untracked.len()),
        }
    }

    pub(super) fn push(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.run(
            true,
            window,
            cx,
            |t, gh| {
                let (env, hooks) = hook_env(&t.config, &t.dir)?;
                let gh = gh.context("no GitHub login")?;
                let to = skyelab_git::push_with(&t.dir, &gh, &env, hooks == Some(true))?;
                Ok(hooks_note(format!("Pushed to {to}"), hooks))
            },
            |this, note, _, cx| {
                this.publish_note = Some(note.into());
                this.reload_thread_details(cx);
            },
        );
    }

    /// Fetches and fast-forwards to the upstream; refused when the tree is dirty or the branch diverged.
    pub(super) fn pull(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.run(
            true,
            window,
            cx,
            |t, gh| {
                let (env, hooks) = hook_env(&t.config, &t.dir)?;
                let gh = gh.context("no GitHub login")?;
                let note = skyelab_git::pull_ff(&t.dir, &gh, &env, hooks == Some(true))?;
                Ok(hooks_note(note, hooks))
            },
            |this, note, _, cx| {
                this.publish_note = Some(note.into());
                this.reload_thread_details(cx);
            },
        );
    }

    /// The thread's Details card reads its ahead/behind counts and diff size again.
    fn reload_thread_details(&self, cx: &mut Context<Self>) {
        if let Some(view) = self.thread.as_ref().and_then(|t| t.upgrade()) {
            view.update(cx, |t, cx| t.load_details(cx));
        }
    }

    pub(super) fn open_pr(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = self.pr_title.read(cx).value().to_string();
        let body = self.pr_body.read(cx).value().to_string();
        self.run(
            true,
            window,
            cx,
            move |t, gh| {
                let url =
                    skyelab_git::create_pr(&t.dir, &gh.context("no GitHub login")?, &title, &body)?;
                let saved =
                    lock(&t.store).and_then(|s| s.set_thread_pr_url(t.thread_id, Some(&url)));
                saved.map(|()| url.clone()).map_err(|e| {
                    e.context(format!(
                        "opened {url}, but saving the link on the thread failed"
                    ))
                })
            },
            |this, url, _, cx| {
                this.publish_note = Some(format!("Opened {url}").into());
                if let Some(view) = this.thread.as_ref().and_then(|t| t.upgrade()) {
                    view.update(cx, |t, cx| t.set_pr_url(Some(url), cx));
                }
            },
        );
    }

    pub(super) fn render_publish(&self, cx: &mut Context<Self>) -> AnyElement {
        let loading = self.changes.is_none() && self.error.is_none();
        let commit_label = self.commit_button_label();
        let tracked_left = self.changes.as_ref().map_or(0, tracked);
        let nothing = loading || (tracked_left == 0 && self.selected.is_empty());
        let untracked = self.changes.as_ref().map_or(0, |c| c.untracked.len());
        let note = untracked_note(self.selected.len(), untracked);
        let button = |id: &'static str, label: String| {
            Button::new(id)
                .small()
                .label(label)
                .flex_shrink_0()
                .disabled(self.busy)
        };
        // Push and Open PR run under the thread's account (re-checked when they run); say which, up front.
        let thread = self.thread.as_ref().and_then(|t| t.upgrade());
        let account = thread.as_ref().map(|t| t.read(cx).account_badge().chip());
        // Once the thread has a PR, the PR row opens it instead (as the details card's menu does).
        let pr_url = thread.and_then(|t| t.read(cx).thread.as_ref()?.pr_url.clone());
        let theme = cx.theme();
        v_flex()
            .px_4()
            .py_3()
            .gap_2()
            .border_b_1()
            .border_color(theme.border)
            .children(account.map(|badge| {
                h_flex()
                    .gap_2()
                    .text_size(ui::META)
                    .text_color(theme.muted_foreground)
                    .child("Pushes and opens PRs as")
                    .child(badge)
            }))
            .child(
                h_flex()
                    .items_start()
                    .gap_2()
                    .child(
                        div().flex_1().child(
                            TextField::new(&self.commit_message)
                                .small()
                                .accessibility_label("Commit message"),
                        ),
                    )
                    .children(self.generate_button(Gen::Commit, cx)),
            )
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        button("commit", commit_label)
                            .primary()
                            .disabled(self.busy || nothing)
                            .on_click(cx.listener(|this, _, window, cx| this.commit(window, cx))),
                    )
                    .child(
                        button("push", "Push".into())
                            .outline()
                            .on_click(cx.listener(|this, _, window, cx| this.push(window, cx))),
                    ),
            )
            .children(note.map(|n| {
                div()
                    .id("commit-untracked-note")
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(n)
            }))
            .map(|v| match pr_url {
                Some(url) => v.child(
                    h_flex()
                        .justify_end()
                        .debug_selector(|| "view-pr".into())
                        .child(
                            Button::new("view-pr")
                                .small()
                                .outline()
                                .icon(crate::ui::SkyeIcon::ExternalLink)
                                .label("View PR")
                                .tooltip(url.clone())
                                .on_click(move |_, _, cx| {
                                    if super::thread_render::opens_in_browser(&url) {
                                        cx.open_url(&url);
                                    }
                                }),
                        ),
                ),
                None if !self.pr_form => v.child(
                    h_flex().justify_end().child(
                        button("pr-form-open", "Pull request…".into())
                            .debug_selector(|| "pr-form-open".into())
                            .ghost()
                            .icon(crate::ui::SkyeIcon::GitPullRequest)
                            .tooltip("Write a title and description, then open a pull request")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.pr_form = true;
                                this.pr_title.update(cx, |i, cx| i.focus(window, cx));
                                cx.notify();
                            })),
                    ),
                ),
                None => v
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                div().flex_1().child(
                                    TextField::new(&self.pr_title)
                                        .small()
                                        .accessibility_label("Pull request title"),
                                ),
                            )
                            .children(self.generate_button(Gen::Pr, cx))
                            .child(div().debug_selector(|| "open-pr".into()).child(
                                button("open-pr", "Open PR".into()).outline().on_click(
                                    cx.listener(|this, _, window, cx| this.open_pr(window, cx)),
                                ),
                            )),
                    )
                    .child(
                        TextField::new(&self.pr_body)
                            .small()
                            .accessibility_label("Pull request description"),
                    ),
            })
            .children(self.publish_error.clone().map(|e| {
                div()
                    .id("publish-error")
                    .text_xs()
                    .text_color(crate::ui::ink(theme, theme.danger))
                    .child(e)
            }))
            .children(self.publish_note.clone().map(|n| {
                div()
                    .id("publish-note")
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(n)
            }))
            .into_any_element()
    }
}
