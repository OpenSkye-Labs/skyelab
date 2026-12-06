//! What a sidebar thread row shows of its thread's session (status, an approval wait, the working timer) and which
//! account and binding its project folder resolves to.

use super::panels::Ask;
use super::{Workspace, thread::ThreadView};
use crate::ui::Status;
use gpui::{AppContext as _, Context, Entity, Window};
use skyelab_store::Thread;
use std::collections::HashMap;
use std::path::PathBuf;

impl Workspace {
    /// Each open view's session state, by thread id: an open view knows it now, the stored row only as of its last load.
    /// A delegated child waiting on the user shows on its open ancestors too (T3 flags a subagent's approval up its
    /// chain), an approval over a question or plan.
    pub(super) fn live_rows(&self, cx: &gpui::App) -> HashMap<i64, RowState> {
        let mut parents = HashMap::new();
        let mut rows: HashMap<i64, RowState> = self
            .open_threads
            .iter()
            .filter_map(|v| {
                let v = v.read(cx);
                let state = RowState {
                    status: v.row_status(),
                    ask: waiting_ask(v),
                    started_ms: v.turn_started_ms,
                };
                let t = v.thread.as_ref()?;
                if let Some(p) = t.parent_thread_id {
                    parents.insert(t.id, p);
                }
                Some((t.id, state))
            })
            .collect();
        // A thread's own ask wins; among its descendants', an approval does.
        let own: HashMap<i64, Ask> = rows
            .iter()
            .filter_map(|(id, r)| Some((*id, r.ask?)))
            .collect();
        for (&from, &ask) in &own {
            let mut id = from;
            // The hop cap also stops a cycle in a damaged store.
            for _ in 0..=skyelab_core::delegation::MAX_DEPTH {
                let Some(&parent) = parents.get(&id) else {
                    break;
                };
                let Some(row) = rows.get_mut(&parent) else {
                    break;
                };
                if !own.contains_key(&parent) && row.ask != Some(Ask::Approval) {
                    row.ask = Some(ask);
                }
                id = parent;
            }
        }
        rows
    }

    /// Resolves each project's account in the background (it touches the disk), then redraws the sidebar. A newer
    /// call replaces (cancels) an older one, so the latest config wins.
    pub(super) fn resolve_project_accounts(&mut self, cx: &mut Context<Self>) {
        let config = self.config.clone();
        let projects: Vec<(i64, PathBuf)> = self
            .projects
            .iter()
            .map(|p| (p.id, p.path.clone()))
            .collect();
        let task = cx.background_spawn(async move {
            let mut bindings = std::collections::HashMap::new();
            let accounts = projects
                .into_iter()
                .map(|(id, path)| {
                    if let Some(b) = config.binding_for(&path) {
                        bindings.insert(id, b.path.clone());
                    }
                    (id, config.default_for(&path).cloned())
                })
                .collect();
            (accounts, bindings)
        });
        self._project_accounts = Some(cx.spawn(async move |this, cx| {
            let (resolved, bindings) = task.await;
            let _ = this.update(cx, |this, cx| {
                this.project_accounts = resolved;
                this.previews.bindings = bindings;
                this.sync_gh_sources(cx);
                this.refresh_sidebar(cx);
            });
        }));
    }
}

/// A thread row's session state: what its status says, what it waits on the user for, when its turn started.
#[derive(Clone, Copy)]
pub(super) struct RowState {
    pub status: Status,
    pub ask: Option<Ask>,
    pub started_ms: Option<i64>,
}

impl RowState {
    pub(super) fn running(self) -> bool {
        matches!(self.status, Status::Starting | Status::Running)
    }

    /// On the Working shelf: busy and not waiting on the user. A thread waiting for an answer is the user's turn, so
    /// it lists by time with its ask badge, as T3's `isThreadWorking` does.
    pub(super) fn working(self) -> bool {
        self.running() && self.ask.is_none()
    }
}

/// The state a row shows: its open view's, else its stored row's (a thread working with no view open).
pub(super) fn row_state(live: &HashMap<i64, RowState>, t: &Thread) -> RowState {
    live.get(&t.id).copied().unwrap_or(RowState {
        status: Status::parse(&t.status),
        ask: None,
        started_ms: None,
    })
}

/// What the thread's agent waits on the user for: a permission, a question or a plan (T3's sidebar status).
pub(super) fn waiting_ask(v: &ThreadView) -> Option<Ask> {
    // shortcut: only the last 32 items are checked (a waiting agent adds nothing after its ask, so it is near the
    // end); scan further if asks ever get buried.
    v.session.as_ref()?;
    v.items.iter().rev().take(32).find_map(|i| match i {
        super::thread_model::Item::Approval(a) if a.decision.is_none() => Some(Ask::of(&a.tool)),
        _ => None,
    })
}

impl ThreadView {
    /// The agent waits on the user's answer, so nothing runs: no "Working for" line.
    pub(super) fn asks_user(&self) -> bool {
        self.session.is_some() && waits_in_turn(&self.items)
    }

    /// Leaves a wait on the user out of the turn's "Working for" (hidden while the ask waits): once it is answered, the
    /// turn's start moves forward by the wait.
    pub(super) fn pause_while_asked(&mut self) {
        let now = crate::ui::now_ms();
        match (self.asks_user(), self.asked_ms) {
            (true, None) => self.asked_ms = Some(now),
            (false, Some(at)) => {
                self.asked_ms = None;
                if let Some(start) = &mut self.turn_started_ms {
                    *start += now - at;
                }
            }
            _ => {}
        }
    }
}

/// Whether the current turn (the rows since the last prompt) waits on an ask: an older turn's open plan doesn't hold
/// a new one.
pub(super) fn waits_in_turn(items: &[super::thread_model::Item]) -> bool {
    use super::thread_model::Item;
    items
        .iter()
        .rev()
        .take_while(|i| !matches!(i, Item::Prompt(_)))
        .any(|i| matches!(i, Item::Approval(a) if a.decision.is_none()))
}

/// What a sidebar row shows of an open view. The sidebar is rebuilt when this changes, not on every notify (a streamed
/// delta or a keystroke notifies the view too).
#[derive(Clone, PartialEq)]
pub(super) struct RowSig {
    id: Option<i64>,
    state: (Status, Option<Ask>, Option<i64>),
    pr_url: Option<String>,
}

impl RowSig {
    /// The agent waits on the user's answer.
    pub(super) fn asks(&self) -> bool {
        self.state.1.is_some()
    }
}

pub(super) fn row_sig(v: &ThreadView) -> RowSig {
    RowSig {
        id: v.thread.as_ref().map(|t| t.id),
        state: (v.row_status(), waiting_ask(v), v.turn_started_ms),
        pr_url: v.thread.as_ref().and_then(|t| t.pr_url.clone()),
    }
}

/// An open view's subscriptions, and the row state the sidebar last drew for it.
pub(super) struct ThreadSubs {
    pub sig: RowSig,
    pub _subs: [gpui::Subscription; 2],
}

impl Workspace {
    /// An open view notified: the sidebar is rebuilt when what its row shows changed, not on every notify; a
    /// background run that starts waiting on a permission answer says so.
    pub(super) fn thread_changed(
        &mut self,
        view: &Entity<ThreadView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Cheap, and a parent's Lineage may have loaded after the child's last change.
        self.sync_lineage(view, cx);
        let sig = row_sig(view.read(cx));
        let (asked, turn_began) = match self.thread_subs.get_mut(&view.entity_id()) {
            Some(subs) if subs.sig == sig => return,
            Some(subs) => {
                let asked = sig.asks() && !subs.sig.asks();
                let began = sig.state.2.is_some() && sig.state.2 != subs.sig.state.2;
                subs.sig = sig;
                (asked, began)
            }
            None => (false, false),
        };
        // A turn runs on whatever the folder has checked out now: the row names it from the start (#76).
        if turn_began {
            self.record_branch(view, cx);
        }
        // A background run (a scheduled one has nobody watching) waits on this answer: say so.
        if asked && view.read(cx).owned_by(window) {
            self.approval_needed(view, window, cx);
        }
        self.refresh_sidebar(cx)
    }

    /// Records the branch `view`'s folder has checked out as its thread's own (the row's label, #76). A worktree
    /// thread already has its worktree's branch; a folder off any branch (detached, not git) records nothing.
    pub(super) fn record_branch(&mut self, view: &Entity<ThreadView>, cx: &mut Context<Self>) {
        let v = view.read(cx);
        let Some(t) = v.thread.as_ref().filter(|t| t.worktree_path.is_none()) else {
            return;
        };
        let (id, dir, store) = (t.id, v.cwd.clone(), v.backend.store.clone());
        let task = cx.background_spawn(async move {
            // Read under the store lock, so reads racing each other store in the order they read git.
            let store = super::lock(&store)?;
            let Some(branch) = skyelab_git::current_branch(&dir).ok().flatten() else {
                return anyhow::Ok(None);
            };
            store.set_thread_branch(id, &branch)?;
            anyhow::Ok(Some(branch))
        });
        let view = view.downgrade();
        // shortcut: one finished task per thread stays in the map until the next read; prune if it ever matters.
        let read = cx.spawn(async move |this, cx| {
            let Ok(Some(branch)) = task.await else { return };
            _ = this.update(cx, |this, cx| {
                // The view's copy too: its footer compares it with the folder's branch (#261).
                _ = view.update(cx, |v, cx| {
                    if let Some(t) = v.thread.as_mut() {
                        t.branch = Some(branch.clone());
                        cx.notify();
                    }
                });
                this.update_row(id, |t| t.branch = Some(branch), cx)
            });
        });
        self.branch_reads.insert(id, read);
    }
}
