//! A client's follow-up reaches any thread clients are listed, whether a tab shows it or not (docs/remote.md).

use super::Workspace;
use super::remote::refused;
use super::remote_queue::FIRST_LOAD_WAIT;
use super::thread::ThreadView;
use crate::remote::Reply;
use gpui::{AppContext as _, Context, Entity, Window};
use skyelab_protocol::{ErrorCode, RpcError};

/// A follow-up's answer and its daemon call's gate, cancelled once the device is revoked or disconnected.
pub(super) type SendCall = (Reply<()>, skyelab_daemon::CallGate);

impl Workspace {
    pub(super) fn live_view(&self, id: i64, cx: &gpui::App) -> Option<Entity<ThreadView>> {
        self.open_view(id, cx).or_else(|| self.shared_view(id, cx))
    }

    /// A follow-up to a thread no window has open: it opens in the background and resumes under its binding.
    pub(super) fn remote_send_unopened(
        &mut self,
        id: i64,
        text: String,
        call: SendCall,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let session = self.sharing_session(cx);
        // Its project may not be loaded yet: wait for the first load (bounded, as a held start does).
        if self.starts.loading.is_some() {
            let (wait, timer) = (
                self.starts.wait.clone(),
                cx.background_executor().timer(FIRST_LOAD_WAIT),
            );
            cx.spawn_in(window, async move |this, cx| {
                use futures::FutureExt as _;
                futures::select! {
                    _ = wait.recv_async().fuse() => {},
                    () = timer.fuse() => {},
                }
                let _ = this.update_in(cx, |this, window, cx| {
                    this.starts.loaded();
                    if this.still_wanted(&call, session, cx) {
                        this.remote_send(id, &text, call, window, cx);
                    }
                });
            })
            .detach();
            return;
        }
        let store = self.backend.store.clone();
        let row = cx.background_spawn(async move { super::lock(&store)?.listed_thread(id) });
        cx.spawn_in(window, async move |this, cx| {
            let row = row.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if !this.still_wanted(&call, session, cx) {
                    return;
                }
                let reply = &call.0;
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
                    return this.remote_send(id, &text, call, window, cx);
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
                this.send_when_ready(&view, (id, text, session), call, window, cx);
            });
        })
        .detach(); // `this` is weak: a closed window drops the call
    }

    /// The client still waits, its device wasn't cut off, and sharing stayed on in the session it arrived in.
    fn still_wanted(
        &self,
        (reply, gate): &SendCall,
        session: Option<u64>,
        cx: &Context<Self>,
    ) -> bool {
        !reply.is_disconnected() && !gate.cancelled() && self.sharing_session(cx) == session
    }

    /// Sends once `view`'s row has loaded and no launch is under way; a load that fails is answered with that.
    pub(super) fn send_when_ready(
        &mut self,
        view: &Entity<ThreadView>,
        (id, text, session): (i64, String, Option<u64>),
        call: SendCall,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let handle = window.window_handle();
        let mut pending = Some((text, call));
        self.wait_on(view, cx, move |_, view, cx| {
            let v = view.read(cx);
            if not_ready(v) {
                return false;
            }
            let Some((text, call)) = pending.take() else {
                return true;
            };
            if v.read_only {
                // The details (paths, store errors) stay in this machine's tab.
                let why = match v.error {
                    Some(_) => "the thread couldn't be loaded here",
                    None => "this thread has ended",
                };
                let _ = call.0.send(Err(refused(why)));
                return true;
            }
            let ws = cx.weak_entity();
            // `wait_on` observes without a Window, and sending needs one.
            cx.defer(move |cx| {
                let _ = handle.update(cx, |_, window, cx| {
                    ws.update(cx, |ws, cx| {
                        if ws.still_wanted(&call, session, cx) {
                            ws.remote_send(id, &text, call, window, cx);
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
