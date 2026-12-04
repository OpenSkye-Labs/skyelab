//! The Files tab and the Preview tab on another machine's thread (protocol 1.12): listed and read there through its
//! `git` calls, read-only. A machine older than 1.12 keeps the "not available" note.

use super::super::Workspace;
use super::super::center::Page;
use crate::environment::RemoteEnv;
use gpui::{Context, Entity, Window};
use skyelab_protocol::GitAt;
use std::path::Path;

impl Workspace {
    /// The remote thread the page shows, if any.
    pub(in crate::workspace) fn shown_remote_view(
        &self,
    ) -> Option<Entity<super::super::thread::ThreadView>> {
        match &self.page {
            Page::RemoteThread(view) => view.upgrade(),
            _ => None,
        }
    }

    /// The remote thread on the page, when its machine lists and reads its files for this device (1.12).
    pub(in crate::workspace) fn remote_files(
        &self,
        cx: &gpui::App,
    ) -> Option<(Entity<RemoteEnv>, GitAt)> {
        let Page::RemoteThread(view) = &self.page else {
            return None;
        };
        let view = view.upgrade()?;
        let v = view.read(cx);
        (v.remote_speaks_git(cx)).then_some((v.remote_env()?.clone(), v.remote_git_at()?))
    }

    /// A file a remote thread's timeline names (that machine's path), in the Preview tab: read there, relative to the
    /// thread's folder there. A path outside it isn't asked for.
    pub(in crate::workspace) fn open_remote_preview(
        &mut self,
        env: Entity<RemoteEnv>,
        at: GitAt,
        path: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cwd = match at {
            GitAt::Thread(id) => (env.read(cx).threads.iter())
                .find(|t| t.id == id)
                .map(|t| t.row.cwd.clone()),
            GitAt::Project(id) => (env.read(cx).projects.iter())
                .find(|p| p.id == id)
                .map(|p| p.path.clone()),
        };
        let rel = match (path.is_absolute(), cwd) {
            (false, _) => path.to_owned(),
            (true, Some(cwd)) => match path.strip_prefix(&cwd) {
                Ok(rel) => rel.to_owned(),
                Err(_) => return,
            },
            (true, None) => return,
        };
        let rel = rel.to_string_lossy().replace('\\', "/");
        let tab = self.show_preview_tab(window, cx);
        tab.update(cx, |t, cx| t.show_remote(&env, at, rel, window, cx));
    }
}
