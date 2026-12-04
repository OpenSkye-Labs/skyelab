//! What the daemon serves: [`Backend`] answers each RPC, [`StoreBackend`] is the real one.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use skyelab_core::AccountsConfig;

use skyelab_protocol::{
    ErrorCode, PermissionAnswer, Project, RpcError, ShellSnapshot, Thread, ThreadEvent, TurnOptions,
};
use skyelab_store::{RowChange, Store};

use crate::Origin;
pub use crate::not_wired::NotWired;
use crate::not_wired::no_options;
#[path = "backend_accounts.rs"]
mod backend_accounts;
#[path = "backend_terminal.rs"]
mod backend_terminal;
use crate::shell::{Hub, ShellFeed};
use backend_accounts::{accounts, projects_with_scripts, read_rows, wire_project, wire_thread};
pub use backend_terminal::TerminalSpec;
use serde_json::Value;
use skyelab_protocol::{DelegateOp, Delegator};

/// Answers RPC calls. Called from a blocking thread, so implementations may block.
pub trait Backend: Send + Sync + 'static {
    fn list_projects(&self) -> Result<Vec<Project>, RpcError>;
    fn list_threads(&self, project_id: i64) -> Result<Vec<Thread>, RpcError>;
    fn thread_events_since(&self, thread_id: i64, seq: i64) -> Result<Vec<ThreadEvent>, RpcError>;
    /// Returns the new thread's id.
    fn start_thread(&self, project_id: i64, prompt: &str) -> Result<i64, RpcError>;
    fn send_message(&self, thread_id: i64, text: &str) -> Result<(), RpcError>;
    /// A start with the composer's model, effort, mode or attachments (1.10). A backend that can't honour them
    /// refuses rather than run the thread without them.
    fn start_thread_with(
        &self,
        project_id: i64,
        prompt: &str,
        o: TurnOptions,
    ) -> Result<i64, RpcError> {
        no_options(&o)?;
        self.start_thread(project_id, prompt)
    }
    /// As [`Backend::start_thread_with`], for a follow-up.
    fn send_message_with(
        &self,
        thread_id: i64,
        text: &str,
        o: TurnOptions,
    ) -> Result<(), RpcError> {
        no_options(&o)?;
        self.send_message(thread_id, text)
    }
    fn interrupt(&self, thread_id: i64) -> Result<(), RpcError>;
    fn answer_permission(&self, _: i64, _: &str, _: PermissionAnswer) -> Result<(), RpcError> {
        NotWired::err()
    }
    fn answer_questions(&self, _: i64, _: &str, _: &[Vec<String>]) -> Result<(), RpcError> {
        NotWired::err()
    }
    /// Settled, snoozed until a time, or neither (never both: [`StoreBackend`] refuses that).
    fn shelve_thread(&self, _: i64, _: bool, _: Option<i64>) -> Result<(), RpcError> {
        NotWired::err()
    }
    /// Every listed project and thread, then each change to them (1.7). See [`ShellFeed`].
    fn subscribe_shell(&self) -> Result<ShellFeed, RpcError> {
        NotWired::err()
    }
    /// A `delegate` call (1.8) from `origin`, the calling machine as the connection proved it.
    fn delegate(&self, _: &Origin, _: Delegator, _: DelegateOp) -> Result<Value, RpcError> {
        NotWired::err()
    }
    /// This machine's providers, accounts and usage (1.9), which the app keeps current. `None`: not shared.
    fn resources(&self) -> Option<crate::Resources> {
        None
    }
    /// Where a terminal another device opens here starts, and with what (1.13): a project's folder or a thread's,
    /// never a path the device sends.
    fn terminal_spec(
        &self,
        _project_id: i64,
        _thread_id: Option<i64>,
        _script_id: Option<i64>,
    ) -> Result<TerminalSpec, RpcError> {
        NotWired::err()
    }
    /// The subfolders a typed path lists here (1.11).
    fn browse_folder(&self, _: &str) -> Result<skyelab_protocol::FolderListing, RpcError> {
        NotWired::err()
    }
    /// Adds a folder here as a project bound to `account` (1.11).
    fn add_project(&self, _: &str, _: Option<&str>) -> Result<Project, RpcError> {
        NotWired::err()
    }
}

/// Runs agents for remote requests. The daemon never launches anything itself. An implementation resolves the
/// folder's account once (`AccountsConfig::resolve`), records it on the thread row, and passes that same account
/// to `skyelab_agent::start`, which aborts if the folder resolves elsewhere by spawn time.
pub trait Agents: Send + Sync + 'static {
    fn start_thread(&self, project_id: i64, prompt: &str) -> Result<i64, RpcError>;
    fn send_message(&self, thread_id: i64, text: &str) -> Result<(), RpcError>;
    /// A start with the composer's choices (1.10): the app checks each against this machine's own providers.
    fn start_thread_with(
        &self,
        project_id: i64,
        prompt: &str,
        o: TurnOptions,
    ) -> Result<i64, RpcError> {
        no_options(&o)?;
        self.start_thread(project_id, prompt)
    }
    /// As [`Agents::start_thread_with`], for a follow-up.
    fn send_message_with(
        &self,
        thread_id: i64,
        text: &str,
        o: TurnOptions,
    ) -> Result<(), RpcError> {
        no_options(&o)?;
        self.send_message(thread_id, text)
    }
    fn interrupt(&self, thread_id: i64) -> Result<(), RpcError>;
    /// Answers the permission request `request_id` the thread's agent waits on.
    fn answer_permission(&self, _: i64, _: &str, _: PermissionAnswer) -> Result<(), RpcError> {
        NotWired::err()
    }
    /// Answers the AskUserQuestion `request_id` the thread's agent waits on: one list of labels per question.
    fn answer_questions(&self, _: i64, _: &str, _: &[Vec<String>]) -> Result<(), RpcError> {
        NotWired::err()
    }
    /// Puts the thread on a shelf through the app, so its sidebar changes with its store.
    fn shelve_thread(&self, _: i64, _: bool, _: Option<i64>) -> Result<(), RpcError> {
        NotWired::err()
    }
    /// Runs a `delegate` call; this machine checks its own links, logins, binding and caps.
    fn delegate(&self, _: &Origin, _: Delegator, _: DelegateOp) -> Result<Value, RpcError> {
        NotWired::err()
    }
    /// Binds the existing folder `dir` (links already followed) to `account` through the app's own Add project
    /// path and lists it. `account` is this machine's own (local) account id: `StoreBackend` has already mapped the
    /// id published in its resources back to it. `None` only for a folder that already resolves.
    fn add_project(&self, _: &Path, _: Option<&str>) -> Result<Project, RpcError> {
        NotWired::err()
    }
}

/// Keeps one reply well under a client's message limit; a client pages by asking again from the last seq.
pub const MAX_EVENTS_PER_REPLY: usize = 500;
/// Encoded events in one reply (or one push) stay under this: half the client's 16 MiB message limit.
pub const MAX_REPLY_BYTES: usize = 8 << 20;

/// Reads come from the store; agent calls go to `A`.
pub struct StoreBackend<A> {
    store: Arc<Mutex<Store>>,
    agents: A,
    accounts: Option<PathBuf>,
    /// Started by the first `subscribe_shell`, so a backend nobody streams from runs no worker.
    hub: OnceLock<Hub>,
    resources: crate::Resources,
    /// What `~` means in a typed path here.
    home: Option<PathBuf>,
    /// Keys the id an email-shaped account id goes out as (`skyelab_core::published_id`); `None`: it goes out as
    /// `private`.
    secret: Option<String>,
}

impl<A: Agents> StoreBackend<A> {
    /// A backend that sends no account labels.
    pub fn new(store: Store, agents: A) -> Self {
        Self::shared(Arc::new(Mutex::new(store)), agents, None)
    }

    /// Reads a store the app also writes, so both see the same threads (including an in-memory fallback).
    /// `accounts` is this machine's accounts.toml, which names each thread's account for clients.
    pub fn shared(store: Arc<Mutex<Store>>, agents: A, accounts: Option<PathBuf>) -> Self {
        Self {
            store,
            agents,
            accounts,
            hub: OnceLock::new(),
            resources: crate::Resources::default(),
            home: dirs::home_dir(),
            secret: None,
        }
    }

    /// Reads `~` as `home` (tests).
    pub fn with_home(mut self, home: Option<PathBuf>) -> Self {
        self.home = home;
        self
    }

    /// Shares `resources` instead of a value of its own, so a caller holding them can set what this serves.
    pub fn with_resources(mut self, resources: crate::Resources) -> Self {
        self.resources = resources;
        self
    }

    /// The secret that keys published account ids (the same one the app's resources use).
    pub fn with_published_ids(mut self, secret: Option<String>) -> Self {
        self.secret = secret;
        self
    }

    fn accounts(&self) -> AccountsConfig {
        accounts(self.accounts.as_deref())
    }

    /// What another device may browse and add (1.11): see `folders::Reach`.
    fn reach(&self) -> Result<crate::folders::Reach, RpcError> {
        // Fails closed: without its accounts their dirs can't be denied, so no folder is shared.
        let accounts = match &self.accounts {
            Some(path) => AccountsConfig::load(path).map_err(|e| {
                eprintln!("skyelab-daemon: sharing no folders: {e:#}");
                internal(
                    "this machine's account settings can't be read, so it shares no folders now",
                )
            })?,
            None => AccountsConfig::default(),
        };
        // No accounts.toml, or no account in it: nothing could be bound here, and nothing would be denied.
        if accounts.accounts.is_empty() {
            return Err(internal(
                "this machine has no accounts set up, so it shares no folders",
            ));
        }
        let projects = self.with_store(|s| s.list_projects())?;
        let projects = projects.into_iter().map(|p| p.path);
        Ok(crate::folders::Reach::new(
            self.home.clone(),
            projects,
            &accounts,
        ))
    }

    fn with_store<T>(&self, f: impl FnOnce(&Store) -> anyhow::Result<T>) -> Result<T, RpcError> {
        let store = self
            .store
            .lock()
            .map_err(|_| internal("store lock poisoned"))?;
        // The detail (paths, SQL) stays in this machine's log; the client gets a generic error.
        f(&store).map_err(|e| {
            eprintln!("skyelab-daemon: store error: {e:#}");
            internal("store error")
        })
    }
}

fn internal(message: &str) -> RpcError {
    RpcError::new(ErrorCode::Internal, message)
}

impl<A: Agents> Backend for StoreBackend<A> {
    fn resources(&self) -> Option<crate::Resources> {
        Some(self.resources.clone())
    }

    fn terminal_spec(
        &self,
        project_id: i64,
        thread_id: Option<i64>,
        script_id: Option<i64>,
    ) -> Result<TerminalSpec, RpcError> {
        self.terminal_spec_here(project_id, thread_id, script_id)
    }

    fn browse_folder(&self, path: &str) -> Result<skyelab_protocol::FolderListing, RpcError> {
        crate::folders::browse(path, self.home.as_deref(), &self.reach()?)
    }

    fn add_project(&self, path: &str, account: Option<&str>) -> Result<Project, RpcError> {
        let dir = crate::folders::project_dir(path, self.home.as_deref(), &self.reach()?)?;
        let secret = self.secret.as_deref();
        let account = account
            .map(|a| crate::folders::local_account(&self.accounts(), secret, a))
            .transpose()?;
        self.agents.add_project(&dir, account.as_deref())
    }

    fn list_projects(&self) -> Result<Vec<Project>, RpcError> {
        let projects = self.with_store(projects_with_scripts)?;
        let accounts = self.accounts();
        Ok(projects
            .into_iter()
            .map(|(p, scripts)| wire_project(p, scripts, &accounts))
            .collect())
    }

    fn list_threads(&self, project_id: i64) -> Result<Vec<Thread>, RpcError> {
        let (threads, mut previews, mut from) = self.with_store(|s| {
            Ok((
                s.list_threads(project_id)?,
                s.last_replies(Some(project_id))?,
                s.all_delegated_from()?,
            ))
        })?;
        let accounts = self.accounts();
        Ok(threads
            .into_iter()
            .map(|t| {
                let (preview, from) = (previews.remove(&t.id), from.remove(&t.id));
                wire_thread(t, preview, &accounts, from, self.secret.as_deref())
            })
            .collect())
    }

    fn thread_events_since(&self, thread_id: i64, seq: i64) -> Result<Vec<ThreadEvent>, RpcError> {
        let events = self.with_store(|s| s.events_since(thread_id, seq))?;
        let mut bytes = 0;
        // At least one event per page, so paging always makes progress; `event` keeps each one under the cap.
        Ok(events
            .into_iter()
            .take(MAX_EVENTS_PER_REPLY)
            .map(event)
            .take_while(|e| {
                bytes += encoded_len(e);
                bytes <= MAX_REPLY_BYTES
            })
            .collect())
    }

    fn start_thread(&self, project_id: i64, prompt: &str) -> Result<i64, RpcError> {
        self.agents.start_thread(project_id, prompt)
    }

    fn send_message(&self, thread_id: i64, text: &str) -> Result<(), RpcError> {
        self.agents.send_message(thread_id, text)
    }

    fn start_thread_with(
        &self,
        project_id: i64,
        prompt: &str,
        options: TurnOptions,
    ) -> Result<i64, RpcError> {
        self.agents.start_thread_with(project_id, prompt, options)
    }

    fn send_message_with(
        &self,
        thread_id: i64,
        text: &str,
        options: TurnOptions,
    ) -> Result<(), RpcError> {
        self.agents.send_message_with(thread_id, text, options)
    }

    fn interrupt(&self, thread_id: i64) -> Result<(), RpcError> {
        self.agents.interrupt(thread_id)
    }

    fn answer_permission(
        &self,
        thread_id: i64,
        request_id: &str,
        decision: PermissionAnswer,
    ) -> Result<(), RpcError> {
        self.agents
            .answer_permission(thread_id, request_id, decision)
    }

    fn answer_questions(
        &self,
        thread_id: i64,
        request_id: &str,
        answers: &[Vec<String>],
    ) -> Result<(), RpcError> {
        self.agents.answer_questions(thread_id, request_id, answers)
    }

    fn shelve_thread(
        &self,
        thread_id: i64,
        settled: bool,
        snoozed_until: Option<i64>,
    ) -> Result<(), RpcError> {
        if settled && snoozed_until.is_some() {
            let both = "a thread is settled or snoozed, not both";
            return Err(RpcError::new(ErrorCode::BadRequest, both));
        }
        self.agents.shelve_thread(thread_id, settled, snoozed_until)
    }

    fn delegate(
        &self,
        origin: &Origin,
        caller: Delegator,
        op: DelegateOp,
    ) -> Result<Value, RpcError> {
        self.agents.delegate(origin, caller, op)
    }

    fn subscribe_shell(&self) -> Result<ShellFeed, RpcError> {
        let hub = match self.hub.get() {
            Some(hub) => hub,
            None => {
                let (path, secret) = (self.accounts.clone(), self.secret.clone());
                let read = Box::new(move |s: &Mutex<Store>, rows: &[RowChange]| {
                    // Read before the store's lock, which the app's UI thread may be waiting on.
                    let accounts = accounts(path.as_deref());
                    match s.lock() {
                        Ok(s) => read_rows(&s, rows, &accounts, secret.as_deref()),
                        Err(_) => None,
                    }
                });
                let hub = Hub::start(&self.store, read).map_err(|e| {
                    eprintln!("skyelab-daemon: can't start the shell stream: {e}");
                    internal("can't start the shell stream")
                })?;
                // Two first subscribers at once: the loser's hub is dropped, its worker ends on the next write.
                let _ = self.hub.set(hub);
                self.hub.get().ok_or_else(|| internal("shell stream"))?
            }
        };
        hub.subscribe(|| {
            let (projects, threads, mut previews, mut from) = self.with_store(|s| {
                Ok((
                    projects_with_scripts(s)?,
                    s.list_all_threads()?,
                    s.last_replies(None)?,
                    s.all_delegated_from()?,
                ))
            })?;
            let accounts = self.accounts();
            Ok(ShellSnapshot {
                seq: 0,
                projects: projects
                    .into_iter()
                    .map(|(p, scripts)| wire_project(p, scripts, &accounts))
                    .collect(),
                threads: threads
                    .into_iter()
                    .map(|t| {
                        let (preview, from) = (previews.remove(&t.id), from.remove(&t.id));
                        wire_thread(t, preview, &accounts, from, self.secret.as_deref())
                    })
                    .collect(),
                truncated: false,
            })
        })
    }
}

/// Store event → wire event, for [`crate::Daemon::push_event`]. One too big for [`MAX_REPLY_BYTES`] keeps its
/// seq and kind but carries a short notice instead, so a client never gets a frame over its limit.
pub fn event(e: skyelab_store::Event) -> ThreadEvent {
    let mut ev = ThreadEvent {
        thread_id: e.thread_id,
        seq: e.seq,
        kind: e.kind,
        payload_json: e.payload_json,
        created_at: e.created_at,
    };
    let len = encoded_len(&ev);
    if len > MAX_REPLY_BYTES {
        let notice = format!(
            "[This event is too large to show remotely ({} MiB). Open the thread on its own machine.]",
            len >> 20
        );
        // Same shape as the original: a prompt row is a JSON string, an agent row an `Event` (shown as text).
        ev.payload_json = if ev.payload_json.starts_with('"') {
            serde_json::Value::String(notice).to_string()
        } else {
            serde_json::json!({"Assistant": {"content": [{"type": "text", "text": notice}]}})
                .to_string()
        };
    }
    ev
}

/// The snapshot as one message under [`MAX_REPLY_BYTES`], for the wire: the newest threads that fit, archived ones
/// only after every active one, marked `truncated` when some were left out. This machine's own (in-process) snapshot
/// is never cut.
// shortcut: projects are never cut; a machine with megabytes of project rows alone would still overflow.
pub(crate) fn bound(mut s: ShellSnapshot) -> ShellSnapshot {
    let len = |v: serde_json::Result<Vec<u8>>| v.map_or(usize::MAX, |v| v.len());
    // The envelope (`{"type":"response","id":…,"result":{"kind":"shell","data":{"seq":…}}}`) fits in this.
    let mut bytes = 256 + len(serde_json::to_vec(&s.projects));
    if bytes.saturating_add(len(serde_json::to_vec(&s.threads))) <= MAX_REPLY_BYTES {
        return s;
    }
    let before = s.threads.len();
    // Stable: newest first within active, then archived.
    s.threads.sort_by_key(|t| t.row.archived_at.is_some());
    let mut full = false;
    s.threads.retain(|t| {
        if !full {
            bytes = bytes.saturating_add(len(serde_json::to_vec(t)) + 1);
            full = bytes > MAX_REPLY_BYTES;
        }
        !full
    });
    s.threads
        .sort_by_key(|t| (std::cmp::Reverse(t.updated_at), std::cmp::Reverse(t.id)));
    s.truncated = s.threads.len() < before;
    s
}

/// Bytes `ev` takes inside a reply.
fn encoded_len(ev: &ThreadEvent) -> usize {
    serde_json::to_vec(ev).map_or(usize::MAX, |v| v.len())
}
