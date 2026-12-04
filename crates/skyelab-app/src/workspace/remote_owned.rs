//! A client's follow-up reaches any thread clients are listed, whether a tab shows it or not (docs/remote.md).
//! A follow-up that can't go in at once (no view yet, its row loading, its agent starting) joins its thread's queue.
//! One driver per thread, owned by the app rather than a window, opens the thread if needed and sends the queue in
//! arrival order through whichever window serves remote calls by then.

use super::Workspace;
use super::remote::refused;
use super::thread::ThreadView;
use crate::remote::Reply;
use gpui::{AppContext as _, AsyncApp, Context, Entity, Global, WeakEntity, Window};
use skyelab_protocol::{ErrorCode, RpcError};
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

/// A follow-up's answer and its daemon call's gate, cancelled once the device is revoked or disconnected.
pub(super) type SendCall = (Reply<()>, skyelab_daemon::CallGate);

/// Under the daemon's own 30 s wait, as `remote_reply::DELIVERY_WAIT` is, so the client hears why.
const QUEUE_WAIT: Duration = Duration::from_secs(20);
/// How often a waiting driver looks again without a notify (a view dropped notifies no one).
const RECHECK: Duration = Duration::from_millis(500);

struct Pending {
    text: String,
    options: skyelab_protocol::TurnOptions,
    call: SendCall,
    /// The sharing session it arrived in: sharing off (or off and on again) revoked it.
    session: Option<u64>,
    since: Instant,
}

/// Follow-ups waiting per thread id; an entry exists exactly while its driver runs.
#[derive(Default)]
struct Queues(HashMap<i64, VecDeque<Pending>>);

impl Global for Queues {}

impl Workspace {
    pub(super) fn live_view(&self, id: i64, cx: &gpui::App) -> Option<Entity<ThreadView>> {
        self.open_view(id, cx).or_else(|| self.shared_view(id, cx))
    }

    /// Whether a follow-up to `id` goes through its queue: earlier ones still wait, or the thread can't take one yet
    /// (no view, loading, starting, or read-only, which the driver answers and clears).
    pub(super) fn must_queue(&self, id: i64, cx: &gpui::App) -> bool {
        let queued = cx
            .try_global::<Queues>()
            .is_some_and(|q| q.0.contains_key(&id));
        queued
            || self
                .live_view(id, cx)
                .is_none_or(|v| not_ready(v.read(cx)) || v.read(cx).read_only)
    }

    /// Queues a follow-up to thread `id`, starting its driver when none runs.
    pub(super) fn queue_send(
        &mut self,
        id: i64,
        text: String,
        options: skyelab_protocol::TurnOptions,
        call: SendCall,
        cx: &mut Context<Self>,
    ) {
        let pending = Pending {
            text,
            options,
            call,
            session: self.sharing_session(cx),
            since: cx.background_executor().now(),
        };
        let queues = cx.default_global::<Queues>();
        if let Some(queue) = queues.0.get_mut(&id) {
            return queue.push_back(pending);
        }
        queues.0.insert(id, VecDeque::from([pending]));
        let store = self.backend.store.clone();
        cx.spawn(async move |_, cx| drive(id, store, cx).await)
            .detach();
    }
}

/// Runs `f` on the workspace that serves remote calls now (the one that queued may have closed since).
fn on_hub<R>(
    cx: &mut AsyncApp,
    f: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) -> R,
) -> Option<R> {
    cx.update(|cx| {
        let (window, ws) = super::windows::hub_workspace(cx)?;
        window
            .update(cx, |_, window, cx| {
                ws.update(cx, |ws, cx| f(ws, window, cx))
            })
            .ok()
    })
}

fn closing() -> RpcError {
    crate::remote::internal("this machine closed its windows; try again")
}

/// Answers every follow-up still queued for `id` with `error`, and ends its driver.
fn fail_all(id: i64, error: RpcError, cx: &mut gpui::App) {
    let queue = cx.default_global::<Queues>().0.remove(&id);
    for p in queue.into_iter().flatten() {
        let _ = p.call.0.send(Err(error.clone()));
    }
}

async fn drive(id: i64, store: super::SharedStore, cx: &mut AsyncApp) {
    let Some(view) = find_or_open(id, store, cx).await else {
        return;
    };
    let (signal, wake) = flume::unbounded();
    let _watch = cx.update(|cx| cx.observe(&view, move |_, _| _ = signal.send(())));
    let view = view.downgrade();
    loop {
        match on_hub(cx, |ws, window, cx| step(ws, id, &view, window, cx)) {
            None => return cx.update(|cx| fail_all(id, closing(), cx)),
            Some(Step::Done) => return,
            Some(Step::Again) => {}
            Some(Step::Wait(left)) => {
                use futures::FutureExt as _;
                let timer = cx.background_executor().timer(left.min(RECHECK));
                futures::select! {
                    _ = wake.recv_async().fuse() => {},
                    () = timer.fuse() => {},
                }
            }
        }
    }
}

/// The thread's view, opened in the background (and resumable) when no window has it; `None` once every queued
/// follow-up was answered with why not.
async fn find_or_open(
    id: i64,
    store: super::SharedStore,
    cx: &mut AsyncApp,
) -> Option<Entity<ThreadView>> {
    if let Some(view) = on_hub(cx, |ws, _, cx| ws.live_view(id, cx)).flatten() {
        return Some(view);
    }
    // What clients are listed: not deleted, not a side chat, its project not removed.
    let read = cx.background_spawn(async move { super::lock(&store)?.shell_thread(id) });
    let row = match read.await {
        Ok(Some(row)) => row,
        Ok(None) => {
            cx.update(|cx| fail_all(id, not_listed(id), cx));
            return None;
        }
        Err(e) => {
            eprintln!("skyelab: reading thread {id} for another machine: {e:#}");
            cx.update(|cx| fail_all(id, crate::remote::internal("store error"), cx));
            return None;
        }
    };
    let opened = on_hub(cx, |ws, window, cx| {
        if !prune(id, ws.sharing_session(cx), cx) {
            return Ok(None);
        }
        // Another call or the user opened it during the read.
        if let Some(view) = ws.live_view(id, cx) {
            return Ok(Some(view));
        }
        if !super::thread::can_continue(&row) {
            let why = super::thread::history_refusal(&row);
            return Err(refused(
                why.unwrap_or_else(|| "this thread has ended".into()),
            ));
        }
        let (config, backend) = (ws.config.clone(), ws.backend.clone());
        let view = cx.new(|cx| ThreadView::open(row, config, backend, window, cx));
        super::projects::name_project(&ws.projects, &view, cx);
        ws.add_thread_tab(view.clone(), false, window, cx);
        Ok(Some(view))
    });
    let error = match opened {
        Some(Ok(view)) => return view,
        Some(Err(why)) => why,
        None => closing(),
    };
    cx.update(|cx| fail_all(id, error, cx));
    None
}

enum Step {
    Done,
    Again,
    Wait(Duration),
}

/// One look at the queue's head and the view: send it, drop it, or wait.
fn step(
    ws: &mut Workspace,
    id: i64,
    view: &WeakEntity<ThreadView>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Step {
    let now = cx.background_executor().now();
    if !prune(id, ws.sharing_session(cx), cx) {
        return Step::Done;
    }
    let queues = cx.default_global::<Queues>();
    let Some(head) = queues.0.get(&id).and_then(|q| q.front()) else {
        return Step::Done;
    };
    let waited = now.saturating_duration_since(head.since);
    let live = view
        .upgrade()
        .filter(|v| ws.live_view(id, cx).as_ref() == Some(v));
    let Some(view) = live else {
        fail_all(id, crate::remote::internal("the thread's tab closed"), cx);
        return Step::Done;
    };
    let v = view.read(cx);
    if not_ready(v) {
        if waited < QUEUE_WAIT {
            return Step::Wait(QUEUE_WAIT - waited);
        }
        let queue = cx.default_global::<Queues>().0.get_mut(&id);
        if let Some(late) = queue.and_then(|q| q.pop_front()) {
            let error = crate::remote::internal("the agent didn't take it in time");
            let _ = late.call.0.send(Err(error));
        }
        return Step::Again;
    }
    if v.read_only {
        // Its load failed, or it can't continue. A background view nobody looks at closes too, so the next
        // follow-up loads the thread afresh. The details (paths, store errors) stay in this machine's log.
        let why = match &v.error {
            Some(e) => {
                eprintln!("skyelab: thread {id} didn't load for another machine: {e}");
                "the thread couldn't be loaded here"
            }
            None => "this thread has ended",
        };
        let shown = ws.shows_thread(id, cx)
            || ws.other_windows(cx).iter().any(|(_, other)| {
                other
                    .upgrade()
                    .is_some_and(|o| o.read(cx).shows_thread(id, cx))
            });
        let unseen = v.background && !shown;
        fail_all(id, refused(why), cx);
        if unseen {
            ws.close_thread(&view, window, cx);
        }
        return Step::Done;
    }
    let queue = cx.default_global::<Queues>().0.get_mut(&id);
    let Some(p) = queue.and_then(|q| q.pop_front()) else {
        return Step::Again;
    };
    if !ws.open_threads.contains(&view) {
        ws.track_thread(&view, window, cx);
    }
    ws.remote_send_now(&view, &p.text, &p.options, p.call.0, window, cx);
    Step::Again
}

/// Drops the follow-ups nobody may run any more: the client stopped waiting, its device was cut off, or sharing
/// went off. `false` once none is left, and the driver ends.
fn prune(id: i64, session: Option<u64>, cx: &mut gpui::App) -> bool {
    let queues = cx.default_global::<Queues>();
    let Some(queue) = queues.0.get_mut(&id) else {
        return false;
    };
    queue.retain(|p| {
        let (reply, gate) = &p.call;
        !reply.is_disconnected() && !gate.cancelled() && p.session == session
    });
    if queue.is_empty() {
        queues.0.remove(&id);
        return false;
    }
    true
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
