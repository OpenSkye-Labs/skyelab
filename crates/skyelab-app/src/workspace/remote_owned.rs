//! This machine owns its threads (as T3's server does): a client's follow-up reaches any listed thread here, whether
//! a tab shows it or not. A thread with no view opens in the background (no focus, as a remote start does) and
//! resumes through the same `ThreadView` launch a local resume takes, under its folder's binding. Views are found
//! app-wide first, so one thread never gets a second view or agent.

use super::Workspace;
use super::remote::refused;
use super::thread::ThreadView;
use crate::remote::Reply;
use gpui::{AppContext as _, Context, Entity, Window};
use skyelab_protocol::{ErrorCode, RpcError};

impl Workspace {
    /// Thread `id`'s view in this window, else in any other window on this store.
    pub(super) fn live_view(&self, id: i64, cx: &gpui::App) -> Option<Entity<ThreadView>> {
        self.open_view(id, cx).or_else(|| self.shared_view(id, cx))
    }

    /// A follow-up to a thread no window has open: reads its row, opens it in the background, and sends once the row
    /// loaded. Refused at once when it isn't listed here or can never be continued.
    pub(super) fn remote_send_unopened(
        &mut self,
        id: i64,
        text: String,
        reply: Reply<()>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The sharing session it arrived in: turned off (or off and on again) meanwhile, that access was revoked.
        let session = self.sharing_session(cx);
        let store = self.backend.store.clone();
        let row = cx.background_spawn(async move { super::lock(&store)?.listed_thread(id) });
        cx.spawn_in(window, async move |this, cx| {
            let row = row.await;
            let _ = this.update_in(cx, |this, window, cx| {
                // Its client stopped waiting, or sharing went off meanwhile: it doesn't run.
                if reply.is_disconnected() || this.sharing_session(cx) != session {
                    return;
                }
                let row = match row {
                    Ok(Some(row)) => row,
                    Ok(None) => return drop(reply.send(Err(not_listed(id)))),
                    Err(e) => {
                        eprintln!("skyelab: reading thread {id} for another machine: {e:#}");
                        return drop(reply.send(Err(crate::remote::internal("store error"))));
                    }
                };
                // Another call or the user opened it while the row was read.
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
                this.send_when_loaded(&view, (id, text, session), reply, window, cx);
            });
        })
        .detach(); // one short read; `this` is weak, so a closed window drops it (the client hears it timed out)
    }

    /// Runs the follow-up once `view`'s row has loaded (it is read-only until then).
    fn send_when_loaded(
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
            if view.read(cx).read_only {
                return false;
            }
            let Some((text, reply)) = pending.take() else {
                return true;
            };
            let ws = cx.weak_entity();
            // The observer has no Window, and sending needs one.
            cx.defer(move |cx| {
                let _ = handle.update(cx, |_, window, cx| {
                    ws.update(cx, |ws, cx| {
                        if !reply.is_disconnected() && ws.sharing_session(cx) == session {
                            ws.remote_send(id, &text, reply, window, cx);
                        }
                    })
                });
            });
            true
        });
    }
}

fn not_listed(id: i64) -> RpcError {
    RpcError::new(ErrorCode::NotFound, format!("no thread {id} listed here"))
}
