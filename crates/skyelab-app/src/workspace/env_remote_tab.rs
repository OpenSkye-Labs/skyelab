//! Another machine's thread tab: what its events open here. Its Changes tab (protocol 1.12) reads and acts on that
//! machine through its `git` calls; every other event names this machine's folders, scripts or store, and none of
//! those applies to another machine's thread.

use super::super::Workspace;
use super::super::center::Page;
use super::super::changes::ChangesView;
use super::super::thread::{ThreadView, ThreadViewEvent};
use crate::environment::RemoteEnv;
use gpui::{AppContext as _, Context, Entity, Window};

impl Workspace {
    pub(in crate::workspace) fn add_remote_tab(
        &mut self,
        view: Entity<ThreadView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let sub = cx.subscribe_in(
            &view,
            window,
            |this, view, e: &ThreadViewEvent, window, cx| match e {
                ThreadViewEvent::RemoteStarted => {
                    if let Some(env) = view.read(cx).remote_env().cloned() {
                        env.update(cx, |e, cx| e.load_threads(cx));
                    }
                    // Now the thread's own folder (a new worktree's branch), no longer its project's.
                    view.update(cx, |v, cx| v.refresh_footer(cx));
                }
                ThreadViewEvent::OpenChanges | ThreadViewEvent::OpenPath(_) => {
                    this.open_remote_changes(view, window, cx);
                }
                ThreadViewEvent::OpenChangesFocused => {
                    if let Some(c) = this.open_remote_changes(view, window, cx) {
                        gpui::Focusable::focus_handle(c.read(cx), cx).focus(window, cx);
                    }
                }
                ThreadViewEvent::Git(action) => {
                    if let Some(tab) = this.open_remote_changes(view, window, cx) {
                        tab.update(cx, |c, cx| c.run_git(*action, window, cx));
                    }
                }
                // The card's script: run there, as the palette's Run script does (ids are that machine's).
                ThreadViewEvent::RunScript(s) => {
                    let run = super::super::terminals::RunRemoteScript { id: s.id };
                    this.on_run_remote_script(&run, window, cx);
                }
                ThreadViewEvent::Preview(path, _) => {
                    let v = view.read(cx);
                    let at = v.remote_git_at().filter(|_| v.remote_speaks_git(cx));
                    if let (Some(env), Some(at)) = (v.remote_env().cloned(), at) {
                        this.open_remote_preview(env, at, path, window, cx);
                    }
                }
                _ => {}
            },
        );
        self.env.tabs.push((view.clone(), sub));
        self.show(Page::RemoteThread(view.downgrade()), window, cx);
    }

    /// Retry made `new` for the machine `old` was: open Changes and Files tabs on it read through the new connection.
    pub(in crate::workspace) fn rebind_git_tabs(
        &mut self,
        old: &Entity<RemoteEnv>,
        new: &Entity<RemoteEnv>,
        cx: &mut Context<Self>,
    ) {
        for changes in self.changes_views.iter().filter_map(|c| c.upgrade()) {
            changes.update(cx, |c, cx| c.rebind_remote(old, new, cx));
        }
        for (tab, _) in &self.env.tabs {
            if tab.read(cx).remote_env() == Some(new) {
                tab.update(cx, |t, cx| t.refresh_footer(cx));
            }
        }
        self.files_follow_thread(cx);
    }

    /// The Changes tab of a remote thread, shown in the right dock: its open one, else a new one. `None` before the
    /// thread exists there or when its machine is older than 1.12.
    pub(in crate::workspace) fn open_remote_changes(
        &mut self,
        view: &Entity<ThreadView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<ChangesView>> {
        let (env, id) = {
            let v = view.read(cx);
            (v.remote_env()?.clone(), v.remote_thread_id()?)
        };
        if !view.read(cx).remote_speaks_git(cx) {
            return None;
        }
        crate::analytics::open_page(skyelab_core::analytics::Page::Changes);
        self.changes_views.retain(|c| c.upgrade().is_some());
        let open = (self.changes_views.iter().filter_map(|c| c.upgrade()))
            .find(|c| c.read(cx).shows_remote(&env, id));
        if let Some(changes) = open {
            changes.update(cx, |c, cx| c.refresh(cx));
            self.show_right_panel(changes.entity_id().into(), window, cx);
            return Some(changes);
        }
        let changes = cx.new(|cx| ChangesView::new_remote(env, id, view, window, cx));
        self.add_right_panel(changes.clone(), window, cx);
        self.changes_views.push(changes.downgrade());
        cx.notify();
        Some(changes)
    }

    /// The remote thread the window showed at quit, once its machine is connected and lists it: opened, unless the
    /// window has moved on to another page meanwhile.
    pub(in crate::workspace) fn restore_remote(
        &mut self,
        env: &Entity<RemoteEnv>,
        cx: &mut Context<Self>,
    ) {
        let Some((host, id)) = self.env.restore.clone() else {
            return;
        };
        let e = env.read(cx);
        let ready = e.state == crate::environment::ConnState::Connected
            && e.threads.iter().any(|t| t.id == id);
        if !e.host.eq_ignore_ascii_case(&host) || !ready {
            return;
        }
        self.env.restore = None;
        if !matches!(self.page, Page::Welcome) {
            return;
        }
        let (handle, ws, env) = (self.window_handle, cx.entity().downgrade(), env.clone());
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                let _ = ws.update(cx, |ws, cx| ws.open_thread_on(env, id, window, cx));
            });
        });
    }
}
