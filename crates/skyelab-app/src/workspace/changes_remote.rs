//! A Changes tab for another machine's thread (protocol 1.12): that machine reads its diff with its own Changes
//! code (`git changes`) and runs Commit / Push / Pull / Open PR under its own binding of the folder. This tab only
//! draws what it got and sends what was clicked; nothing on this machine's disk is read, watched or run.
//! Live: read again every few seconds while the tab is open (a read that finds the same diff draws nothing).

use super::ChangesView;
use crate::environment::RemoteEnv;
use crate::workspace::changes_model::wire;
use crate::workspace::thread::ThreadView;
use gpui::{Context, Entity, SharedString, Task, Window};
use skyelab_protocol::{GitAt, GitOp, GitReply};
use std::path::PathBuf;
use std::time::Duration;

/// How often an open tab reads the other machine's diff again.
const POLL: Duration = Duration::from_secs(4);

pub(in crate::workspace) struct RemoteSource {
    pub(in crate::workspace) env: Entity<RemoteEnv>,
    pub(in crate::workspace) thread_id: i64,
    /// A read is on its way: a poll waits for it rather than drop it (that machine would read again for nothing).
    loading: bool,
    _poll: Task<()>,
}

impl ChangesView {
    /// The tab for thread `thread_id` on `env`'s machine, following `view` (its title).
    pub fn new_remote(
        env: Entity<RemoteEnv>,
        thread_id: i64,
        view: &Entity<ThreadView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // Never a folder here: tabs are told apart by `remote`, and nothing on this disk is named by it.
        let dir = PathBuf::from(format!("remote:{}#{thread_id}", env.read(cx).host));
        let title = view.read(cx).title();
        let mut this = Self::blank(dir, None, title, Some(view), window, cx);
        let poll = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(POLL).await;
                if this.update(cx, |c, cx| c.reload_if_changed(cx)).is_err() {
                    break;
                }
            }
        });
        this.remote = Some(RemoteSource {
            env,
            thread_id,
            loading: false,
            _poll: poll,
        });
        this.refresh(cx);
        this
    }

    /// Shows this tab's thread on `env`'s machine.
    pub(in crate::workspace) fn shows_remote(
        &self,
        env: &Entity<RemoteEnv>,
        thread_id: i64,
    ) -> bool {
        self.remote
            .as_ref()
            .is_some_and(|r| &r.env == env && r.thread_id == thread_id)
    }

    /// Follows thread `thread_id` of the same machine (its folder's tab, as a local tab follows its folder's thread).
    pub(in crate::workspace) fn retarget_remote(&mut self, thread_id: i64) {
        if let Some(r) = self.remote.as_mut() {
            (r.thread_id, r.loading) = (thread_id, false);
        }
    }

    /// Retry made `new` for the machine `old` was: this tab reads and acts through the new connection.
    pub(in crate::workspace) fn rebind_remote(
        &mut self,
        old: &Entity<RemoteEnv>,
        new: &Entity<RemoteEnv>,
        cx: &mut Context<Self>,
    ) {
        if let Some(r) = self.remote.as_mut().filter(|r| &r.env == old) {
            (r.env, r.loading) = (new.clone(), false);
            self.refresh(cx);
        }
    }

    fn ask(&self, op: GitOp, cx: &gpui::App) -> Option<skyelab_client::Pending<GitReply>> {
        self.ask_on(self.remote.as_ref()?.thread_id, op, cx)
    }

    /// `op` for thread `thread_id` there, whichever thread the tab follows now.
    fn ask_on(
        &self,
        thread_id: i64,
        op: GitOp,
        cx: &gpui::App,
    ) -> Option<skyelab_client::Pending<GitReply>> {
        let r = self.remote.as_ref()?;
        Some(r.env.read(cx).client().git(GitAt::Thread(thread_id), op))
    }

    pub(super) fn load_remote(&mut self, skip_same: bool, cx: &mut Context<Self>) {
        let op = GitOp::Changes {
            ignore_whitespace: self.prefs.ignore_whitespace,
        };
        if skip_same && self.remote.as_ref().is_some_and(|r| r.loading) {
            return;
        }
        let Some(pending) = self.ask(op, cx) else {
            return;
        };
        if let Some(r) = self.remote.as_mut() {
            r.loading = true;
        }
        self._load = Some(cx.spawn(async move |this, cx| {
            let answer = pending.recv_async().await;
            // That machine is busy reading for this device: a poll keeps what is shown, the next one asks again.
            let busy = matches!(&answer, Err(skyelab_client::Error::Rpc(e))
                if e.code == skyelab_protocol::ErrorCode::TooManyRequests);
            let loaded = match answer {
                _ if busy && skip_same => {
                    let _ = this.update(cx, |this, _| {
                        if let Some(r) = this.remote.as_mut() {
                            r.loading = false;
                        }
                    });
                    return;
                }
                Ok(GitReply::Changes(c)) => Ok(wire::from_wire(c)),
                Ok(_) => Err(anyhow::anyhow!("that machine answered something else")),
                Err(e) => Err(anyhow::anyhow!("{e}")),
            };
            let _ = this.update(cx, |this, cx| {
                if let Some(r) = this.remote.as_mut() {
                    r.loading = false;
                }
                this.loaded(loaded, skip_same, cx)
            });
        }));
    }

    /// Commit (`then_push`: and push), Push, Pull or Open PR on the other machine, as the buttons here would run them.
    pub(in crate::workspace) fn remote_publish(
        &mut self,
        op: GitOp,
        then_push: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(thread_id) = self.remote.as_ref().map(|r| r.thread_id) {
            self.publish_on(thread_id, op, then_push, window, cx);
        }
    }

    /// `op` for thread `thread_id`, the one shown when it started: a push after it goes there too, and only while the
    /// tab still follows it does the answer clear the ticks and message (another thread's by then).
    fn publish_on(
        &mut self,
        thread_id: i64,
        op: GitOp,
        then_push: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy {
            return;
        }
        let commit = matches!(op, GitOp::Commit { .. });
        let Some(pending) = self.ask_on(thread_id, op, cx) else {
            return;
        };
        (self.busy, self.publish_error, self.publish_note) = (true, None, None);
        cx.notify();
        self._publish = Some(cx.spawn_in(window, async move |this, cx| {
            let result = pending.recv_async().await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.busy = false;
                match result {
                    Ok(GitReply::Done { note }) => this.publish_note = Some(note.into()),
                    Ok(GitReply::PrOpened { url }) => {
                        this.publish_note = Some(format!("Opened {url}").into())
                    }
                    Ok(_) => {
                        this.publish_error = Some("that machine answered something else".into())
                    }
                    Err(e) => this.publish_error = Some(SharedString::from(e.to_string())),
                }
                let ok = this.publish_error.is_none();
                let same = this
                    .remote
                    .as_ref()
                    .is_some_and(|r| r.thread_id == thread_id);
                if ok && commit && same {
                    (this.selected, this.auto_ticks) = (Default::default(), true);
                    this.commit_message
                        .update(cx, |s, cx| s.set_value("", window, cx));
                }
                this.refresh(cx);
                // The thread's footer (branch, changed files) moved with it.
                if let Some(view) = this.thread.as_ref().and_then(|t| t.upgrade()) {
                    view.update(cx, |v, cx| v.refresh_footer(cx));
                }
                if ok && then_push {
                    this.publish_on(thread_id, GitOp::Push, false, window, cx);
                }
                cx.notify();
            });
        }));
    }

    /// The ticked files as Commit sends them, or why there is nothing to send.
    pub(in crate::workspace) fn remote_commit(
        &self,
        message: String,
    ) -> Result<GitOp, SharedString> {
        let mut paths = self
            .picked_paths()
            .ok_or("nothing to commit: tick the files to commit")?;
        let changes = self.changes.as_ref();
        // Every change ticked: named one by one, since that machine commits only files this tab was shown.
        if paths.is_empty() {
            paths = changes
                .map(|c| c.pending.iter().cloned().collect())
                .unwrap_or_default();
        }
        let tree = (changes.and_then(|c| c.tree.clone())).ok_or(
            "the files were changing while the Changes tab loaded; refresh it, then commit",
        )?;
        Ok(GitOp::Commit {
            message,
            paths: paths
                .iter()
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .collect(),
            tree,
        })
    }
}
