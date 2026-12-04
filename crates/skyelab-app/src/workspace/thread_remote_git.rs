//! A remote thread's git state in its footer and the checkout pick of a new one (protocol 1.12): the branch and
//! changed-file count come from that machine (`git branch`), and "New worktree" asks that machine to start the
//! thread in a worktree of its own. A machine older than 1.12 shows neither, as before.

use super::super::ThreadView;
use crate::environment::ConnState;
use crate::workspace::thread::composer::composer_state::Footer;
use gpui::{Context, SharedString, Task};
use skyelab_protocol::{GIT_SINCE_MINOR, GitAt, GitOp, GitReply};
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

    /// The thread's machine answers `git` (1.12): its Changes, Files and git actions can be offered.
    pub(in crate::workspace) fn remote_speaks_git(&self, cx: &gpui::App) -> bool {
        self.remote
            .as_ref()
            .is_some_and(|r| r.env.read(cx).speaks(GIT_SINCE_MINOR))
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
        if self.composer.footer != footer {
            self.composer.footer = footer;
            cx.notify();
        }
    }
}
