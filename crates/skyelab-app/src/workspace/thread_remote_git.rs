//! A remote thread's git state in its footer and the checkout pick of a new one (protocol 1.12): the branch and
//! changed-file count come from that machine (`git branch`), and "New worktree" asks that machine to start the
//! thread in a worktree of its own. A machine older than 1.12 shows neither, as before.

use super::super::ThreadView;
use crate::environment::ConnState;
use crate::workspace::thread::composer::composer_menu::{self, MenuKind};
use crate::workspace::thread::composer::composer_state::Footer;
use gpui::{Context, SharedString, Task};
use skyelab_protocol::{GIT_MORE_SINCE_MINOR, GIT_SINCE_MINOR, GitAt, GitOp, GitReply};
use std::time::Duration;

/// How often a remote footer reads that machine's git state again between turns (a local one follows a folder
/// watch, which can't reach another machine).
pub(in crate::workspace) const REMOTE_FOOTER_POLL: Duration = Duration::from_secs(15);

/// The footer following its machine: read again every [`REMOTE_FOOTER_POLL`] while connected, and at once when the
/// connection comes back (files may have changed there meanwhile).
pub(in crate::workspace) struct FooterFollow {
    /// The machine's connections (`RemoteEnv::ups`) when last read.
    ups: u64,
    _poll: Task<()>,
}

impl FooterFollow {
    pub(super) fn new(ups: u64, cx: &mut Context<ThreadView>) -> Self {
        let poll = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(REMOTE_FOOTER_POLL).await;
                let read = this.update(cx, |v, cx| {
                    let up = |r: &super::RemoteLink| r.env.read(cx).state == ConnState::Connected;
                    if v.remote.as_ref().is_some_and(up) {
                        v.refresh_remote_footer(cx);
                    }
                });
                if read.is_err() {
                    break;
                }
            }
        });
        Self { ups, _poll: poll }
    }
}

impl ThreadView {
    /// T3's "On <machine>" badge: the machine's short name.
    pub(in crate::workspace) fn env_badge(&self) -> Option<String> {
        let r = self.remote.as_ref()?;
        Some(format!(
            "On {}",
            crate::workspace::env_linked::short(&r.host)
        ))
    }

    /// What `git` calls about this thread read there: the thread's folder, or its project's before it exists.
    pub(in crate::workspace) fn remote_git_at(&self) -> Option<GitAt> {
        let r = self.remote.as_ref()?;
        Some(match r.thread_id {
            Some(id) => GitAt::Thread(id),
            None => GitAt::Project(self.project_id),
        })
    }

    /// The folder there (the thread's worktree, else its folder, else its project's; `None` once both left that
    /// machine's list) and the machine's short name. `None` only for a local view.
    pub(in crate::workspace) fn remote_folder(
        &self,
        cx: &gpui::App,
    ) -> Option<(Option<String>, SharedString)> {
        let r = self.remote.as_ref()?;
        let env = r.env.read(cx);
        let row = r
            .thread_id
            .and_then(|id| env.threads.iter().find(|t| t.id == id));
        let folder = match row {
            Some(t) => Some(t.row.worktree_path.clone().unwrap_or(t.row.cwd.clone())),
            None => (env.projects.iter())
                .find(|p| p.id == self.project_id)
                .map(|p| p.path.clone()),
        };
        Some((folder, crate::workspace::env_linked::short(&r.host)))
    }

    /// The thread's PR: its store row's here, or its row's there, only as a GitHub PR link (another machine's text).
    pub(in crate::workspace) fn shown_pr_url(&self, cx: &gpui::App) -> Option<String> {
        if let Some(url) = self.thread.as_ref().and_then(|t| t.pr_url.clone()) {
            return Some(url);
        }
        let r = self.remote.as_ref()?;
        let env = r.env.read(cx);
        let row = env.threads.iter().find(|t| Some(t.id) == r.thread_id)?;
        skyelab_core::github_pr_url(row.row.pr_url.as_deref()?)
    }

    /// The thread's machine answers `git` (1.12): its Changes, Files and git actions can be offered.
    pub(in crate::workspace) fn remote_speaks_git(&self, cx: &gpui::App) -> bool {
        self.remote
            .as_ref()
            .is_some_and(|r| r.env.read(cx).speaks(GIT_SINCE_MINOR))
    }

    /// The thread's machine answers 1.14's `files`, `status`, `branches` and `switch`: its `@` menu, Files marks and
    /// branch picker can be offered.
    pub(in crate::workspace) fn remote_speaks_git_more(&self, cx: &gpui::App) -> bool {
        self.remote
            .as_ref()
            .is_some_and(|r| r.env.read(cx).speaks(GIT_MORE_SINCE_MINOR))
    }

    /// The `@` menu on a remote thread: that machine's models for the thread's provider, then the folder's files as
    /// that machine lists them (by its Files rule). Other menus list this machine's things, so they stay off.
    pub(in crate::workspace) fn load_remote_at_items(
        &mut self,
        kind: MenuKind,
        cx: &mut Context<Self>,
    ) {
        let (Some(r), Some(at)) = (self.remote.as_ref(), self.remote_git_at()) else {
            return;
        };
        if kind != MenuKind::Files || !self.remote_speaks_git_more(cx) {
            return;
        }
        let models: Vec<(String, String)> = (r.models.iter())
            .map(|m| (m.id.clone(), m.label.clone()))
            .collect();
        let mut items = r
            .provider
            .map(|p| composer_menu::model_items(&models, p))
            .unwrap_or_default();
        let pending = r.client.git(at, GitOp::Files);
        cx.spawn(async move |this, cx| {
            // A refusal (a scope off there) or a lost connection lists no files, never this machine's.
            if let Ok(GitReply::Files(files)) = pending.recv_async().await {
                items.extend(composer_menu::file_items(&files));
            }
            let items = std::sync::Arc::new(items);
            let _ = this.update(cx, |this, cx| this.set_menu_items(kind, items, cx));
        })
        .detach();
    }

    /// The thread runs in a worktree of its own there, as its row there says.
    pub(in crate::workspace) fn remote_worktree(&self, cx: &gpui::App) -> bool {
        let Some(r) = self.remote.as_ref() else {
            return false;
        };
        let Some(id) = r.thread_id else {
            return false;
        };
        (r.env.read(cx).threads.iter()).any(|t| t.id == id && t.row.worktree_branch.is_some())
    }

    /// A new thread there picked "New worktree": its start asks for one.
    pub(super) fn remote_new_worktree(&self) -> bool {
        self.wt.use_worktree && self.remote.as_ref().is_some_and(|r| r.thread_id.is_none())
    }

    /// The details card's scripts: the project's there, as that machine lists them (its rows' `scripts`).
    pub(super) fn remote_scripts_follow(&mut self, cx: &mut Context<Self>) {
        let Some(r) = self.remote.as_ref() else {
            return;
        };
        let env = r.env.read(cx);
        let project = env.projects.iter().find(|p| p.id == self.project_id);
        // Another machine's text: invisible characters shown, length bounded, as the palette lists them.
        let list: Vec<(i64, String)> = (project.iter().flat_map(|p| &p.scripts))
            .map(|s| {
                let name = skyelab_core::hidden_text::reveal(&s.name);
                (s.id, name.chars().take(120).collect())
            })
            .collect();
        self.scripts
            .update(cx, |m, cx| m.set_remote_scripts(list, cx));
        self.remote_draft_account(cx);
    }

    /// A new thread there names the account its folder is bound to there (the project row's, 1.14), as a thread
    /// names its own: "Label · id", the label from that machine's resources.
    fn remote_draft_account(&mut self, cx: &mut Context<Self>) {
        let machines = crate::environment::Machines::shared(cx);
        let Some(r) = self.remote.as_ref().filter(|r| r.thread_id.is_none()) else {
            return;
        };
        let env = r.env.read(cx);
        let project = env.projects.iter().find(|p| p.id == self.project_id);
        let Some(id) = project.and_then(|p| p.account_id.clone()) else {
            return;
        };
        let label = (machines.read(cx).all())
            .find(|(h, _)| h.eq_ignore_ascii_case(&env.host))
            .and_then(|(_, m)| {
                m.accounts
                    .iter()
                    .find(|a| a.id == id)
                    .map(|a| a.label.clone())
            });
        let account = match label {
            Some(label) => format!("{label} · {id}"),
            None => id,
        };
        if let Some(r) = self
            .remote
            .as_mut()
            .filter(|r| r.account.as_ref() != Some(&account))
        {
            r.account = Some(account);
            cx.notify();
        }
    }

    /// The machine's connection changed: back up, the footer is read again.
    pub(super) fn footer_follows_connection(&mut self, cx: &mut Context<Self>) {
        let Some(r) = self.remote.as_mut() else {
            return;
        };
        let ups = r.env.read(cx).ups;
        let back = ups != r.footer.ups;
        r.footer.ups = ups;
        if back {
            self.refresh_remote_footer(cx);
        }
    }

    /// The base a new worktree there starts from, as "From <branch>" picked it (1.14); `None`: its current branch.
    pub(super) fn remote_worktree_base(&self, cx: &gpui::App) -> Option<String> {
        self.remote_new_worktree()
            .then(|| self.branch_picker.read(cx).base.clone())?
    }

    /// The machine's name, then its branch and changed-file count when it speaks 1.12.
    pub(in crate::workspace) fn refresh_remote_footer(&mut self, cx: &mut Context<Self>) {
        let Some(r) = &self.remote else {
            return;
        };
        let machine: SharedString = crate::workspace::env_linked::short(&r.host);
        let ask = (self.remote_speaks_git(cx))
            .then(|| self.remote_git_at())
            .flatten()
            .map(|at| r.client.git(at, GitOp::Branch));
        let shown = Footer {
            machine: Some(machine.clone()),
            ..Default::default()
        };
        let Some(pending) = ask else {
            return self.set_footer(shown, cx);
        };
        self.composer.footer_read = Some(cx.spawn(async move |this, cx| {
            let footer = match pending.recv_async().await {
                Ok(GitReply::Branch(b)) => Footer {
                    machine: Some(machine),
                    branch: b.branch.map(Into::into),
                    changes: b.changed.filter(|_| b.repo),
                },
                // A refusal (a scope off there) or a dropped connection shows no git state, never a stale one.
                _ => shown,
            };
            let _ = this.update(cx, |this, cx| this.set_footer(footer, cx));
        }));
    }

    fn set_footer(&mut self, footer: Footer, cx: &mut Context<Self>) {
        // The picker's list follows that machine's checkout (an agent's own switch there too), and fills once it can.
        let moved = self.composer.footer.branch != footer.branch;
        let target = self.remote_picker_target(cx);
        self.branch_picker.update(cx, |p, cx| {
            let same = |a: &Option<_>, b: &Option<_>| match (a, b) {
                (Some((c, x)), Some((d, y))) => std::rc::Rc::ptr_eq(c, d) && x == y,
                (None, None) => true,
                _ => false,
            };
            // Read again when the checkout moved or the target did (a sent thread, a new connection), not per poll.
            let reload = footer.branch.is_some() && (moved || !same(&p.remote, &target));
            p.remote = target;
            if reload {
                p.reload(cx);
            }
        });
        if self.composer.footer != footer {
            self.composer.footer = footer;
            cx.notify();
        }
    }
}
