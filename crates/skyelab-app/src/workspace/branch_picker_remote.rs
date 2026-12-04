//! The picker on another machine's thread (1.14): that machine lists its branches and runs the switch or create, as
//! its own picker would (refused there while the agent works or the folder has uncommitted changes). Nothing of this
//! disk is read. A draft there has no thread to switch, and a worktree thread's branch is its own, so neither lists.

use super::{BranchPicker, Outcome};
use gpui::{AppContext as _, Context, Task};
use skyelab_git::{Branches, Error};
use skyelab_protocol::{GitAt, GitOp, GitReply};
use std::rc::Rc;

/// A remote thread's connection and its thread there.
pub(in crate::workspace) type Target = (Rc<skyelab_client::Client>, GitAt);

impl crate::workspace::thread::ThreadView {
    /// What this view's picker switches through: a sent thread there on a 1.14 machine, not a worktree thread.
    pub(in crate::workspace) fn remote_picker_target(&self, cx: &gpui::App) -> Option<Target> {
        let id = self.remote_thread_id()?;
        if !self.remote_speaks_git_more(cx) || self.remote_worktree(cx) {
            return None;
        }
        Some((self.remote_env()?.read(cx).client(), GitAt::Thread(id)))
    }
}

impl BranchPicker {
    /// A remote thread's list; an older machine, a draft or a refusal lists none (the card then shows no branch row).
    pub(super) fn reload_remote(&mut self, cx: &mut Context<Self>) {
        let Some((client, at)) = self.remote.clone() else {
            return;
        };
        let pending = client.git(at, GitOp::Branches);
        self._load = Some(cx.spawn(async move |this, cx| {
            let branches = match pending.recv_async().await {
                Ok(GitReply::Branches(b)) => Branches {
                    current: b.current,
                    local: b.local,
                    elsewhere: b.elsewhere,
                },
                _ => Branches::default(),
            };
            let _ = this.update(cx, |this, cx| {
                this.branches = branches;
                cx.notify();
            });
        }));
    }

    /// The switch or create for a remote thread, run there; `None` on a local one. A remote view's picker has no
    /// folder here: without its target yet (the footer's first read is on its way) it refuses, never running git on
    /// an empty folder, which git reads as this app's own working directory.
    pub(super) fn remote_task(
        &self,
        name: &str,
        create: bool,
        cx: &gpui::App,
    ) -> Option<Task<skyelab_git::Result<Outcome>>> {
        let Some((client, at)) = self.remote.clone() else {
            let why = "That machine's branches aren't read yet: try again in a moment.";
            return self
                .dir
                .as_os_str()
                .is_empty()
                .then(|| Task::ready(Err(Error::Invalid(why.into()))));
        };
        let branch = name.to_owned();
        let op = match create {
            true => GitOp::CreateBranch { branch },
            false => GitOp::Switch { branch },
        };
        let pending = client.git(at, op);
        Some(cx.background_spawn(async move {
            match pending.recv_async().await {
                Ok(GitReply::Done { .. }) => Ok(Outcome::Done),
                Ok(_) => Err(Error::Invalid(
                    "That machine answered something else.".into(),
                )),
                // That machine's own words: the agent works there, or uncommitted changes hold the switch back.
                Err(skyelab_client::Error::Rpc(e)) => Err(Error::Invalid(e.message)),
                Err(e) => Err(Error::Invalid(e.to_string())),
            }
        }))
    }
}
