//! A client's follow-up reaches any thread clients are listed, whether a tab shows it or not (docs/remote.md).

use super::Workspace;
use super::remote::refused;
use super::thread::ThreadView;
use crate::remote::Reply;
use gpui::{AppContext as _, Context, Entity, Window};
use skyelab_protocol::{ErrorCode, RpcError};

impl Workspace {
    pub(super) fn live_view(&self, id: i64, cx: &gpui::App) -> Option<Entity<ThreadView>> {
        self.open_view(id, cx).or_else(|| self.shared_view(id, cx))
    }

    /// A follow-up to a thread no window has open: it opens in the background and resumes under its binding.
    pub(super) fn remote_send_unopened(
        &mut self,
        id: i64,
        text: String,
        reply: Reply<()>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let session = self.sharing_session(cx);
        let store = self.backend.store.clone();
        let row = cx.background_spawn(async move { super::lock(&store)?.listed_thread(id) });
        cx.spawn_in(window, async move |this, cx| {
            let row = row.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if !this.still_wanted(&reply, session, cx) {
                    return;
                }
                let row = match row {
                    // Only what clients are listed: no side chats, no thread of a removed project.
                    Ok(Some(row))
                        if row.side_of.is_none()
                            && this.projects.iter().any(|p| p.id == row.project_id) =>
                    {
                        row
                    }
                    Ok(_) => return drop(reply.send(Err(not_listed(id)))),
                    Err(e) => {
                        eprintln!("skyelab: reading thread {id} for another machine: {e:#}");
                        return drop(reply.send(Err(crate::remote::internal("store error"))));
                    }
                };
                // Another call or the user opened it during the read.
                if this.live_view(id, cx).is_some() {
                    return this.remote_send(id, &text, reply, window, cx);
                }
                if !super::thread::can_continue(&row) {
                    let why = super::thread::history_refusal(&row);
                    let why = why.unwrap_or_else(|| "this thread has ended".into());
                    return drop(reply.send(Err(refused(why))));
                }
                let (config, backend) = (this.config.clone(), this.backend.clone());
                let view = cx.new(|cx| ThreadView::open(row, config, backend, window, cx));
                super::projects::name_project(&this.projects, &view, cx);
                this.add_thread_tab(view.clone(), false, window, cx);
                this.send_when_ready(&view, (id, text, session), reply, window, cx);
            });
        })
        .detach(); // `this` is weak: a closed window drops the call
    }

    /// The client still waits, in the sharing session it arrived in (sharing off, or off and on, revoked it).
    fn still_wanted(&self, reply: &Reply<()>, session: Option<u64>, cx: &Context<Self>) -> bool {
        !reply.is_disconnected() && self.sharing_session(cx) == session
    }

    /// Sends once `view`'s row has loaded and no launch is under way; a load that fails is answered with that.
    pub(super) fn send_when_ready(
        &mut self,
        view: &Entity<ThreadView>,
        (id, text, session): (i64, String, Option<u64>),
        reply: Reply<()>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let handle = window.window_handle();
        let mut pending = Some((text, reply));
        self.wait_on(view, cx, move |_, view, cx| {
            let v = view.read(cx);
            if not_ready(v) {
                return false;
            }
            let Some((text, reply)) = pending.take() else {
                return true;
            };
            if v.read_only {
                // The details (paths, store errors) stay in this machine's tab.
                let why = match v.error {
                    Some(_) => "the thread couldn't be loaded here",
                    None => "this thread has ended",
                };
                let _ = reply.send(Err(refused(why)));
                return true;
            }
            let ws = cx.weak_entity();
            // `wait_on` observes without a Window, and sending needs one.
            cx.defer(move |cx| {
                let _ = handle.update(cx, |_, window, cx| {
                    ws.update(cx, |ws, cx| {
                        if ws.still_wanted(&reply, session, cx) {
                            ws.remote_send(id, &text, reply, window, cx);
                        }
                    })
                });
            });
            true
        });
    }
}

/// Its row is still loading (read-only, though it can continue and no load error showed), or its agent is starting:
/// a follow-up now would be refused as ended or still starting, so it waits.
pub(super) fn not_ready(v: &ThreadView) -> bool {
    let loading = v.read_only && v.error.is_none();
    v.starting || loading && v.thread.as_ref().is_some_and(super::thread::can_continue)
}

fn not_listed(id: i64) -> RpcError {
    RpcError::new(ErrorCode::NotFound, format!("no thread {id} listed here"))
}
