//! The Files tab on another machine's thread (protocol 1.12): each folder is listed there (`git list_dir`, inside the
//! thread's folder, never a hidden one) when it is opened, as a local folder is, and its change marks come from that
//! machine's `git status` (1.14). Nothing here is watched: the header's Refresh reads the open folders and marks again.

use super::FileTreePanel;
use super::tree_model::Marks;
use crate::environment::RemoteEnv;
use gpui::{AppContext as _, Context, Entity, Task};
use skyelab_core::files::{Entry, EntryKind, Listing};
use skyelab_protocol::{GitAt, GitOp, GitReply};

impl FileTreePanel {
    /// Shows thread (or project) `at` of `env`'s machine: everything starts closed there.
    pub fn set_remote(&mut self, env: Entity<RemoteEnv>, at: GitAt, cx: &mut Context<Self>) {
        let root = crate::workspace::files::preview::remote_root(&env.read(cx).host, at);
        // The same thread through the same connection: nothing to do. After Retry, the new connection reads.
        if root == self.root && self.remote.as_ref().is_some_and(|(e, _)| e == &env) {
            return;
        }
        // No folder watch and no git status here: nothing of this disk is read for it.
        self.generation += 1;
        (self.root, self.remote) = (root, Some((env, at)));
        self.clear(cx);
        (self._watch, self._status) = (None, None);
        self.read_shown(cx);
        self.read_remote_status(cx);
        cx.notify();
    }

    /// The change marks, as that machine's `status` names them (1.14). An older machine, a refusal or a lost
    /// connection marks nothing, never a stale or a local mark.
    pub(super) fn read_remote_status(&mut self, cx: &mut Context<Self>) {
        let Some((env, at)) = self.remote.as_ref() else {
            return;
        };
        let client = env.read(cx).client();
        if !client.speaks_git_more() {
            // A reconnect to an older build: the last connection's marks go too.
            if self.marks != Marks::default() {
                self.marks = Marks::default();
                cx.notify();
            }
            return;
        }
        let (pending, generation) = (client.git(*at, GitOp::Status), self.generation);
        self._status = Some(cx.spawn(async move |this, cx| {
            let marks = match pending.recv_async().await {
                Ok(GitReply::Status(files)) => Marks::from_remote(&files),
                _ => Marks::default(),
            };
            let _ = this.update(cx, |this, cx| {
                if this.generation == generation && this.marks != marks {
                    this.marks = marks;
                    cx.notify();
                }
            });
        }));
    }

    /// Folder `dir`'s listing from the other machine, or `None` for a folder here.
    pub(super) fn list_remote(
        &self,
        dir: &str,
        cx: &mut Context<Self>,
    ) -> Option<Task<anyhow::Result<Listing>>> {
        let (env, at) = self.remote.as_ref()?;
        let pending = (env.read(cx).client()).git(
            *at,
            GitOp::ListDir {
                path: dir.to_owned(),
            },
        );
        Some(cx.background_spawn(async move {
            match pending.recv_async().await {
                Ok(GitReply::Dir(l)) => Ok(Listing {
                    entries: (l.entries.into_iter())
                        .map(|e| Entry {
                            name: e.name,
                            kind: match e.kind {
                                skyelab_protocol::EntryKind::Dir => EntryKind::Dir,
                                skyelab_protocol::EntryKind::File => EntryKind::File,
                                skyelab_protocol::EntryKind::Link => EntryKind::Link,
                            },
                        })
                        .collect(),
                    truncated: l.truncated,
                }),
                Ok(_) => anyhow::bail!("That machine answered something else."),
                Err(e) => anyhow::bail!("{e}"),
            }
        }))
    }
}
