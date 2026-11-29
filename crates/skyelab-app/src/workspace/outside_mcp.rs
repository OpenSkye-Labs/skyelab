//! Apps outside SkyeLab (`skyelab mcp`): the clients the user made (Settings → Connected apps), approving a client's
//! first connection, revoking, and the starts, sends, interrupts and stops a client asks for, run on the UI thread
//! through the same `ThreadView` launch a delegated start takes. Each re-checks the client against the shared copy
//! of `[outside] clients`, which every save replaces before it returns, so a revoke stops calls already queued.

use super::orchestrate::Reply;
use super::thread::ThreadView;
use super::{Workspace, lock};
use gpui::{App, AppContext as _, Context, Global, WeakEntity, Window};
use serde_json::{Value, json};
use skyelab_core::AppSettings;
use skyelab_core::outside_clients::{self as clients, Kind, OutsideClient, OutsideSettings};
use skyelab_store::DelegatedOrigin;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The `delegated_from` origin node of threads outside apps start: never a Tailscale StableID.
pub(crate) const OUTSIDE_NODE: &str = "outside";
const OUTSIDE_MACHINE: &str = "outside app";
pub(crate) const REVOKED: &str = "SkyeLab no longer allows this app: it was revoked in SkyeLab (Settings → \
    Connected apps). Nothing was done.";

pub(crate) type SharedClients = Arc<Mutex<OutsideSettings>>;

/// Where outside clients live, and the shared copy every call checks.
#[derive(Clone)]
pub(crate) struct OutsideLive {
    pub clients: SharedClients,
    pub settings: PathBuf,
    pub data: PathBuf,
}

impl Global for OutsideLive {}

/// The approval the front window asks about, and the clients whose dialog the user closed this run.
#[derive(Default)]
pub(crate) struct OutsidePrompt {
    pub asking: Option<Asking>,
    pub dismissed: HashSet<String>,
}

#[derive(Clone)]
pub(crate) struct Asking {
    pub id: String,
    pub name: String,
    pub account: String,
    /// What the app said about itself (`clientInfo`), cleaned; untrusted.
    pub reported: String,
    pub shown_at: std::time::Instant,
}

impl Global for OutsidePrompt {}

/// Starts in flight by (client id, request id), so a retry gets the same thread.
#[derive(Default)]
struct OutsideStarts(HashMap<(String, String), WeakEntity<ThreadView>>);

impl Global for OutsideStarts {}

pub(crate) fn lock_clients(c: &SharedClients) -> std::sync::MutexGuard<'_, OutsideSettings> {
    c.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Loads `[outside] clients` from `settings` and makes them the app's. Call before `orchestrate::install`.
pub fn set_paths(settings: &Path, data: &Path, cx: &mut App) {
    let loaded = AppSettings::load(settings)
        .map(|s| s.outside)
        .unwrap_or_default();
    cx.set_global(OutsideLive {
        clients: Arc::new(Mutex::new(loaded)),
        settings: settings.to_owned(),
        data: data.to_owned(),
    });
}

/// What a client asks the UI thread to do.
pub enum OutsideOp {
    Start {
        project_id: i64,
        prompt: String,
        worktree: bool,
        request_id: Option<String>,
    },
    Send {
        thread_id: i64,
        text: String,
    },
    Interrupt {
        thread_id: i64,
    },
    Stop {
        thread_id: i64,
    },
}

/// The client as it stands now, if it may still act.
pub(crate) fn allowed(live: &OutsideLive, id: &str, account: &str) -> Option<OutsideClient> {
    lock_clients(&live.clients)
        .find(id)
        .filter(|c| c.approved && c.account == account)
        .cloned()
}

/// The save-time check, under the store lock with the slot claim: the client still exists and is allowed.
pub(crate) fn claim_outside(
    clients: Option<&SharedClients>,
    origin: &DelegatedOrigin,
) -> anyhow::Result<()> {
    if origin.origin_node != OUTSIDE_NODE {
        return Ok(());
    }
    #[cfg(test)]
    if let Some(hook) = BEFORE_SAVE.lock().unwrap_or_else(|e| e.into_inner()).take() {
        hook();
    }
    let ok = clients.is_some_and(|c| {
        lock_clients(c)
            .find(&origin.origin_store)
            .is_some_and(|c| c.approved && c.account == origin.origin_account)
    });
    anyhow::ensure!(ok, "{REVOKED}");
    Ok(())
}

#[cfg(test)]
pub(super) static BEFORE_SAVE: Mutex<Option<Box<dyn FnOnce() + Send>>> = Mutex::new(None);

impl Workspace {
    fn outside_live(&self, cx: &App) -> Result<OutsideLive, String> {
        cx.try_global::<OutsideLive>()
            .cloned()
            .ok_or_else(|| "SkyeLab keeps no settings here, so it can't connect apps".to_owned())
    }

    /// Saves `change` to settings.toml and, before returning, to the shared copy.
    fn save_outside<T>(
        &self,
        live: &OutsideLive,
        change: impl FnOnce(&mut OutsideSettings) -> anyhow::Result<T>,
    ) -> Result<T, String> {
        let (saved, out) = AppSettings::update(&live.settings, |s| change(&mut s.outside))
            .map_err(|e| format!("{e:#}"))?;
        let out = out.map_err(|e| format!("{e:#}"))?;
        // Under the store lock, which a start's row save holds across its `claim_outside` check and the insert: a
        // revoke lands wholly before that check or wholly after the row exists.
        let _store = lock(&self.backend.store).map_err(|e| format!("{e:#}"))?;
        *lock_clients(&live.clients) = saved.outside;
        Ok(out)
    }

    /// Settings → Connected apps → Connect an app: a waiting client for `account` and its token file. Its id.
    pub(crate) fn connect_outside_app(
        &mut self,
        name: &str,
        kind: Kind,
        account: &str,
        cx: &mut Context<Self>,
    ) -> Result<String, String> {
        let live = self.outside_live(cx)?;
        if !self
            .saved_config(cx)
            .accounts
            .iter()
            .any(|a| a.id == account)
        {
            return Err(format!("there is no account '{account}'"));
        }
        let now = crate::ui::now_ms();
        let client =
            clients::make(&live.data, name, kind, account, now).map_err(|e| format!("{e:#}"))?;
        let id = client.id.clone();
        let added = self.save_outside(&live, |s| s.add(client));
        if added.is_err() {
            clients::remove_token(&live.data, &id);
        }
        added?;
        cx.notify();
        Ok(id)
    }

    pub(crate) fn approve_outside_app(
        &mut self,
        id: &str,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let live = self.outside_live(cx)?;
        let found = self.save_outside(&live, |s| Ok(s.approve(id)))?;
        if !found {
            return Err("that app is no longer connected".into());
        }
        self.close_outside_prompt(id, cx);
        Ok(())
    }

    /// Revoke (or Deny): the client, its token file and its live connections go.
    pub(crate) fn revoke_outside_app(
        &mut self,
        id: &str,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let live = self.outside_live(cx)?;
        self.save_outside(&live, |s| Ok(s.remove(id)))?;
        clients::remove_token(&live.data, id);
        if let Some(o) = cx.try_global::<super::orchestrate::Orchestration>() {
            o.server.cut_outside(id);
        }
        self.close_outside_prompt(id, cx);
        Ok(())
    }

    /// Accounts were saved: clients of accounts that are gone go with them.
    pub(crate) fn prune_outside_apps(&mut self, cx: &mut Context<Self>) {
        let Ok(live) = self.outside_live(cx) else {
            return;
        };
        // Only from a file that loaded: a typo while editing it must not delete every connection.
        let Some(Ok(config)) = cx
            .try_global::<super::AccountsFile>()
            .map(|f| skyelab_core::AccountsConfig::load(&f.0))
        else {
            return;
        };
        let accounts = config.accounts;
        if let Ok(gone) = self.save_outside(&live, |s| Ok(s.prune(&accounts))) {
            for c in gone {
                clients::remove_token(&live.data, &c.id);
                if let Some(o) = cx.try_global::<super::orchestrate::Orchestration>() {
                    o.server.cut_outside(&c.id);
                }
            }
        }
    }

    /// Closes the approval dialog; a waiting client isn't asked about again this run.
    pub(crate) fn close_outside_prompt(&mut self, id: &str, cx: &mut Context<Self>) {
        let prompt = cx.default_global::<OutsidePrompt>();
        if prompt.asking.as_ref().is_some_and(|a| a.id == id) {
            prompt.asking = None;
        }
        prompt.dismissed.insert(id.to_owned());
        cx.notify();
    }

    /// The client the approval dialog asks about: (id, its name).
    pub(crate) fn outside_approval_prompt(&self, cx: &App) -> Option<(String, String)> {
        let asking = cx.try_global::<OutsidePrompt>()?.asking.as_ref()?;
        Some((asking.id.clone(), asking.name.clone()))
    }

    /// Outside calls waiting on the UI thread.
    #[cfg(all(test, unix))]
    pub(crate) fn outside_calls_queued(&self, cx: &App) -> usize {
        cx.try_global::<super::orchestrate::Orchestration>()
            .map_or(0, |o| o.host.queued())
    }

    /// A waiting client said hello: ask the user (the dialog in this window), unless they closed its dialog this run.
    pub(super) fn outside_hello(
        &mut self,
        id: &str,
        reported: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Ok(live) = self.outside_live(cx) else {
            return;
        };
        let Some(client) = lock_clients(&live.clients)
            .find(id)
            .filter(|c| !c.approved)
            .cloned()
        else {
            return;
        };
        let prompt = cx.default_global::<OutsidePrompt>();
        if prompt.dismissed.contains(id) || prompt.asking.is_some() {
            return;
        }
        prompt.asking = Some(Asking {
            id: client.id,
            name: client.name,
            account: client.account,
            reported: clients::clean_name(reported),
            shown_at: std::time::Instant::now(),
        });
        self.show_outside_prompt(window, cx);
        cx.notify();
    }

    /// Runs one client op, re-checked against the shared copy first.
    pub(super) fn outside_op(
        &mut self,
        client: OutsideClient,
        op: OutsideOp,
        reply: Reply<Value>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if reply.is_disconnected() {
            return;
        }
        let checked = self.outside_live(cx).and_then(|live| {
            allowed(&live, &client.id, &client.account).ok_or_else(|| REVOKED.to_owned())
        });
        let client = match checked {
            Ok(c) => c,
            Err(why) => {
                let _ = reply.send(Err(why));
                return;
            }
        };
        let answered = match op {
            OutsideOp::Start {
                project_id,
                prompt,
                worktree,
                request_id,
            } => {
                return self.outside_start(
                    &client,
                    (project_id, prompt, worktree, request_id),
                    reply,
                    window,
                    cx,
                );
            }
            OutsideOp::Send { thread_id, text } => {
                return self.outside_send(&client, thread_id, &text, reply, window, cx);
            }
            OutsideOp::Interrupt { thread_id } => match self.open_view(thread_id, cx) {
                Some(view) if view.read(cx).starting => {
                    view.update(cx, |v, cx| v.stop(&super::thread::Stop, window, cx));
                    Ok(json!({"ok": true}))
                }
                Some(_) => {
                    let (tx, rx) = flume::bounded(1);
                    self.remote_interrupt(thread_id, tx, cx);
                    cx.spawn(async move |_, _| {
                        let answer = match rx.recv_async().await {
                            Ok(Ok(())) => Ok(json!({"ok": true})),
                            Ok(Err(e)) => Err(e.message),
                            Err(_) => Err("the interrupt was dropped".to_owned()),
                        };
                        let _ = reply.send(answer);
                    })
                    .detach();
                    return;
                }
                None => Err(format!(
                    "thread {thread_id} isn't running (it ended, or its tab was closed)"
                )),
            },
            OutsideOp::Stop { thread_id } => match self.open_view(thread_id, cx) {
                Some(view) => {
                    view.update(cx, |v, cx| v.stop(&super::thread::Stop, window, cx));
                    Ok(json!({"ok": true}))
                }
                None => Err(format!(
                    "thread {thread_id} isn't running (it ended, or its tab was closed)"
                )),
            },
        };
        let _ = reply.send(answered);
    }

    fn outside_start(
        &mut self,
        client: &OutsideClient,
        (project_id, prompt, worktree, request_id): (i64, String, bool, Option<String>),
        reply: Reply<Value>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let started = (|| {
            let key = request_id.clone().map(|r| (client.id.clone(), r));
            let pending = key
                .as_ref()
                .and_then(|k| cx.try_global::<OutsideStarts>()?.0.get(k)?.upgrade())
                .filter(|v| {
                    super::orchestrate_ui::row_result(v.read(cx)).is_none_or(|r| r.is_ok())
                });
            if let Some(view) = pending {
                return Ok(Err(view));
            }
            if let Some(rid) = &request_id {
                let caller = (OUTSIDE_NODE, client.id.as_str(), 0, client.account.as_str());
                let stored = lock(&self.backend.store)
                    .and_then(|s| s.delegated_by_request(caller, rid))
                    .map_err(|e| format!("{e:#}"))?;
                if let Some(id) = stored {
                    return Ok(Ok(id));
                }
            }
            let project = self
                .projects
                .iter()
                .find(|p| p.id == project_id)
                .cloned()
                .ok_or_else(|| format!("no project {project_id}; call list_projects"))?;
            let account =
                clients::check_target(&self.saved_config(cx), &client.account, &project.path)?
                    .id
                    .clone();
            let origin = DelegatedOrigin {
                origin_node: OUTSIDE_NODE.into(),
                origin_store: client.id.clone(),
                origin_machine: OUTSIDE_MACHINE.into(),
                parent_thread_id: 0,
                parent_title: client.name.clone(),
                origin_account: client.account.clone(),
                depth: 1,
                request_id: request_id.clone(),
            };
            // Refused here so a full client gets no tab; the claim inside the launch, under the store lock, decides.
            lock(&self.backend.store)
                .and_then(|s| {
                    super::child_slots::claim_for(
                        &s,
                        &super::child_slots::remote_key(&origin),
                        None,
                    )
                })
                .map_err(|e| format!("{e:#}"))?;
            let (config, backend) = (self.config.clone(), self.backend.clone());
            let view = cx.new(|cx| {
                let mut v = ThreadView::new(&project, config, backend, window, cx);
                v.remote_parent = Some(origin);
                v.wt.use_worktree = worktree;
                // Never Full access: Ask, or Plan when that is the project's default.
                if v.mode != skyelab_agent::Mode::Plan {
                    v.mode = skyelab_agent::Mode::Default;
                }
                v.required_account = Some(account);
                v
            });
            view.update(cx, |v, cx| v.submit_remote(&prompt, window, cx))?;
            self.add_thread_tab(view.clone(), false, window, cx);
            if let Some(k) = key {
                let starts = &mut cx.default_global::<OutsideStarts>().0;
                starts.retain(|_, v| v.upgrade().is_some());
                starts.insert(k, view.downgrade());
            }
            Ok(Err(view))
        })();
        match started {
            Err(e) => _ = reply.send(Err(e)),
            Ok(Ok(id)) => _ = reply.send(Ok(json!({"thread_id": id}))),
            Ok(Err(view)) => {
                let (tx, rx) = flume::bounded(1);
                super::orchestrate_ui::reply_when_row(&view, None, tx, cx);
                cx.spawn(async move |_, _| {
                    let answer = match rx.recv_async().await {
                        Ok(Ok(id)) => Ok(json!({"thread_id": id})),
                        Ok(Err(why)) => Err(why),
                        Err(_) => Err("the thread's tab closed".to_owned()),
                    };
                    let _ = reply.send(answer);
                })
                .detach();
            }
        }
    }

    fn outside_send(
        &mut self,
        client: &OutsideClient,
        thread_id: i64,
        text: &str,
        reply: Reply<Value>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(view) = self.open_view(thread_id, cx) else {
            let _ = reply.send(Err(format!(
                "thread {thread_id} isn't running here (it ended, or its tab was closed)"
            )));
            return;
        };
        let (starting, running, mode, account) = {
            let v = view.read(cx);
            (
                v.starting,
                v.session.is_some(),
                v.mode,
                v.thread.as_ref().map(|t| t.account_id.clone()),
            )
        };
        if account.as_deref() != Some(client.account.as_str()) {
            let _ = reply.send(Err(format!("no thread {thread_id} you started")));
            return;
        }
        if starting || !running {
            let _ = reply.send(Err(format!(
                "thread {thread_id} isn't running (it is starting, ended or was stopped); check thread_status"
            )));
            return;
        }
        // Ask and Plan only: any looser mode the user picks (and any added later) takes the thread over.
        if !matches!(
            mode,
            skyelab_agent::Mode::Default | skyelab_agent::Mode::Plan
        ) {
            let (label, _) = super::thread_render::mode_picker::mode_label(mode);
            let _ = reply.send(Err(format!(
                "thread {thread_id} was switched to {label} in SkyeLab; apps outside SkyeLab can drive a thread only \
                 in Ask or Plan"
            )));
            return;
        }
        let (tx, rx) = flume::bounded(1);
        view.update(cx, |v, cx| {
            v.on_sent = Some(tx);
            let taken = v.submit_remote(text, window, cx);
            if let Some(tx) = v.on_sent.take() {
                let _ = tx.send(taken);
            }
        });
        cx.spawn(async move |_, _| {
            let answer = match rx.recv_async().await {
                Ok(Ok(())) => Ok(json!({"ok": true})),
                Ok(Err(why)) => Err(why),
                Err(_) => Err("the message was dropped".to_owned()),
            };
            let _ = reply.send(answer);
        })
        .detach();
    }

    #[cfg(all(test, unix))]
    pub(super) fn set_thread_mode_for_test(
        &mut self,
        id: i64,
        mode: skyelab_agent::Mode,
        cx: &mut Context<Self>,
    ) {
        if let Some(view) = self.open_view(id, cx) {
            view.update(cx, |v, cx| {
                v.mode = mode;
                v.write_mode(cx);
            });
        }
    }
}
