//! New thread: which project it starts in, on this machine or a saved one, or ask.

use super::super::{AddProject, NewThread, NewThreadIn, Workspace};
use gpui::{Context, Window};

impl Workspace {
    pub(in crate::workspace) fn new_thread(
        &mut self,
        _: &NewThread,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(on) = self.remote_new_thread_target(cx) {
            return self.new_thread_on(&on, window, cx);
        }
        match self.new_thread_target(cx) {
            Some(id) => self.new_thread_in(&NewThreadIn { id }, window, cx),
            None if self.projects.is_empty() && self.remote_projects(cx).is_empty() => {
                self.pick_project(&AddProject, window, cx)
            }
            None => self.pick_new_thread_project(window, cx),
        }
    }

    /// T3's rule, over this machine's projects and the saved machines': the one project the list is narrowed to,
    /// else the only project; `None`: ask which (or it is a saved machine's, [`Self::remote_new_thread_target`]).
    pub(in crate::workspace) fn new_thread_target(&self, cx: &gpui::App) -> Option<i64> {
        let remote = self.remote_projects(cx).len();
        match (
            self.scope.as_slice(),
            &self.env.remote_scope[..],
            self.projects.as_slice(),
        ) {
            ([id], [], _) => Some(*id),
            (_, [], [only]) if remote == 0 => Some(only.id),
            _ => None,
        }
    }

    /// The same rule when the one project is a saved machine's.
    pub(in crate::workspace) fn remote_new_thread_target(
        &self,
        cx: &gpui::App,
    ) -> Option<super::super::env_mode::NewThreadOn> {
        let remote = self.remote_projects(cx);
        let (host, id) = match (
            self.scope.as_slice(),
            &self.env.remote_scope[..],
            &remote[..],
        ) {
            ([], [(host, id)], _) => (host.clone(), *id),
            ([], [], [(host, p)]) if self.projects.is_empty() => (host.clone(), p.id),
            _ => return None,
        };
        Some(super::super::env_mode::NewThreadOn { host, id })
    }
}
