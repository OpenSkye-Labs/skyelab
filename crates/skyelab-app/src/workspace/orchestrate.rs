//! The app's answers to SkyeLab's MCP tools. Reads run here, on the server's connection thread, against the
//! store and the current accounts. Starts and sends go to the Workspace on the UI thread, which checks the
//! account rule again with its own config and launches through the one `ThreadView` path.

use super::thread_model::Record;
use super::{SharedStore, lock};
use anyhow::Result;
use gpui::{App, Global};
use serde_json::{Value, json};
use skyelab_agent::mcp::{BrowserTool, Caller, DeviceTool, Host, HtmlTool, Proxy, Server, Tool};
use skyelab_agent::{Block, Event};
use skyelab_core::AccountsConfig;
use skyelab_store::Thread;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long a start or send waits for the UI thread.
const UI_TIMEOUT: Duration = Duration::from_secs(30);
/// `read_thread` returns at most this much text (the end of it).
const MAX_READ: usize = 64 << 10;
/// A parent chain longer than this is broken data; it counts as too deep.
const MAX_CHAIN: u32 = 16;

/// The answer to a call from a thread whose agent was stopped or whose tab closed.
pub(super) const CALLER_GONE: &str =
    "this thread isn't running here any more (it was stopped, or its tab closed); nothing was done";

pub type Reply<T> = flume::Sender<Result<T, String>>;

/// A delegated start, checked on the UI thread before it launches.
pub struct StartRequest {
    pub caller: Caller,
    /// The caller's delegation depth, from the store's parent chain.
    pub depth: u32,
    pub project_id: i64,
    pub prompt: String,
    pub worktree: bool,
    pub request_id: Option<String>,
}

/// What only the UI thread can do.
pub enum OrchCall {
    Start {
        request: StartRequest,
        reply: Reply<i64>,
    },
    Send {
        caller: Caller,
        thread_id: i64,
        text: String,
        reply: Reply<()>,
    },
    /// A browser tool, run against the caller's own tab (`browser_agent`).
    Browser {
        caller: Caller,
        tool: BrowserTool,
        reply: Reply<Value>,
    },
    /// A device tool, run against devices the caller claimed (`device_agent`).
    Device {
        caller: Caller,
        tool: DeviceTool,
        reply: Reply<Value>,
    },
    /// A visual reply or its preview (`html_card`); the preview needs a webview.
    Html {
        caller: Caller,
        tool: HtmlTool,
        reply: Reply<Value>,
    },
    /// A delegation call to another machine (`delegate_out.rs`), sent on its linked connection.
    Remote(Box<delegate_out::RemoteCall>),
    /// A thread recorded a child it started on another machine: its details card lists it now.
    ChildRecorded { parent: i64 },
    /// The machines this agent may delegate to.
    Machines { reply: Reply<Vec<Value>> },
    /// A start, send, interrupt or stop from an app outside SkyeLab (`outside_mcp`).
    Outside {
        client: skyelab_core::outside_clients::OutsideClient,
        op: super::outside_mcp::OutsideOp,
        reply: Reply<Value>,
    },
    /// A waiting outside client said hello: the user may be asked now.
    OutsideHello { id: String, reported: String },
}

#[path = "delegate_out.rs"]
pub(super) mod delegate_out;

/// Present when orchestration is on (the socket or pipe could be bound).
pub struct Orchestration {
    pub server: Arc<Server>,
    pub host: Arc<AppHost>,
    pub proxy: Proxy,
}

impl Global for Orchestration {}

/// Starts the server in `run_dir` and makes it the app's. The receiver goes to `Workspace::set_orchestrator`.
pub fn install(
    cx: &mut App,
    run_dir: &Path,
    store: SharedStore,
    config: AccountsConfig,
    proxy: Proxy,
) -> Result<flume::Receiver<OrchCall>> {
    let (calls, rx) = flume::unbounded();
    let host = Arc::new(AppHost {
        store,
        config: Mutex::new(config),
        calls,
        not_linked: Mutex::default(),
        outside: cx.try_global::<super::outside_mcp::OutsideLive>().cloned(),
    });
    let server = Arc::new(Server::start(run_dir, host.clone())?);
    cx.set_global(Orchestration {
        server,
        host,
        proxy,
    });
    Ok(rx)
}

/// The accounts changed (Settings saved): tool calls check against these from now on.
pub fn set_config(cx: &App, config: &AccountsConfig) {
    if let Some(o) = cx.try_global::<Orchestration>()
        && let Ok(mut c) = o.host.config.lock()
    {
        *c = config.clone();
    }
}

pub struct AppHost {
    pub(super) store: SharedStore,
    config: Mutex<AccountsConfig>,
    pub(super) calls: flume::Sender<OrchCall>,
    /// Apps outside SkyeLab, when this app keeps settings.
    pub(super) outside: Option<super::outside_mcp::OutsideLive>,
    /// (machine, account) pairs refused for want of a delegation link there, until a call passes.
    not_linked: Mutex<std::collections::HashSet<(String, String)>>,
}

pub(super) fn ask<T>(
    calls: &flume::Sender<OrchCall>,
    make: impl FnOnce(Reply<T>) -> OrchCall,
) -> Result<T, String> {
    let (reply, answer) = flume::bounded(1);
    calls
        .send(make(reply))
        .map_err(|_| "SkyeLab is closing".to_owned())?;
    // Dropping `answer` on a timeout marks the call abandoned, so the UI won't run it later.
    answer
        .recv_timeout(UI_TIMEOUT)
        .map_err(|_| "SkyeLab did not answer in time".to_owned())?
}

impl AppHost {
    /// Calls waiting on the UI thread.
    #[cfg(all(test, unix))]
    pub(super) fn queued(&self) -> usize {
        self.calls.len()
    }

    pub(super) fn config(&self) -> Result<AccountsConfig, String> {
        self.config
            .lock()
            .map(|c| c.clone())
            .map_err(|_| "accounts are unavailable".to_owned())
    }

    pub(super) fn store<T>(
        &self,
        f: impl FnOnce(&skyelab_store::Store) -> Result<T>,
    ) -> Result<T, String> {
        let store = lock(&self.store).map_err(|e| e.to_string())?;
        f(&store).map_err(|e| format!("{e:#}"))
    }

    /// The thread `id` if this caller may read or drive it: one it delegated (directly or further down), still
    /// under the caller's account. Never the user's other threads, nor the caller's own parent.
    fn drivable(&self, caller: &Caller, id: i64) -> Result<Thread, String> {
        let not_found = || format!("no thread {id} you can reach");
        if !self.descends_from(id, caller.thread_id)? {
            return Err(format!(
                "thread {id} wasn't delegated by this thread; you can only reach threads you started"
            ));
        }
        let (thread, project) = self.store(|s| {
            let thread = s.thread(id)?;
            let project = match &thread {
                Some(t) => s.project(t.project_id)?,
                None => None,
            };
            Ok((thread, project))
        })?;
        let (Some(thread), Some(project)) = (thread, project) else {
            return Err(not_found());
        };
        self.config()?
            .check_drive(&caller.account_id, &thread.account_id, &project.path)
            .map_err(|why| format!("thread {id}: {why}"))?;
        Ok(thread)
    }

    /// Whether `ancestor` is on `id`'s parent chain (`id` itself doesn't count).
    fn descends_from(&self, id: i64, ancestor: i64) -> Result<bool, String> {
        let mut next = self
            .store(|s| s.thread(id))?
            .and_then(|t| t.parent_thread_id);
        for _ in 0..MAX_CHAIN {
            match next {
                Some(p) if p == ancestor => return Ok(true),
                Some(p) => {
                    next = self
                        .store(|s| s.thread(p))?
                        .and_then(|t| t.parent_thread_id)
                }
                None => return Ok(false),
            }
        }
        Ok(false)
    }

    /// How many delegations deep `thread` is: 0 for a user's own thread. A chain that another machine's agent
    /// started counts from the depth stored with its first thread here.
    fn depth(&self, thread: &Thread) -> Result<u32, String> {
        let mut depth = 0;
        let mut top = thread.id;
        let mut parent = thread.parent_thread_id;
        while let Some(id) = parent {
            depth += 1;
            if depth > MAX_CHAIN {
                return Ok(depth);
            }
            top = id;
            parent = self
                .store(|s| s.thread(id))?
                .and_then(|t| t.parent_thread_id);
        }
        let origin = self.store(|s| s.delegated_from(top))?;
        Ok(depth + origin.map_or(0, |o| o.depth))
    }

    fn last_turn(&self, id: i64) -> Result<Option<skyelab_agent::turn_result::TurnResult>, String> {
        last_turn(&self.store, id)
    }

    fn read(&self, thread: &Thread, since_seq: i64) -> Result<Value, String> {
        read(&self.store, thread, since_seq)
    }
}

/// The thread's last finished turn as data: what `wait_thread` adds once the thread is done.
pub(super) fn last_turn(
    store: &SharedStore,
    id: i64,
) -> Result<Option<skyelab_agent::turn_result::TurnResult>, String> {
    let rows = lock(store)
        .and_then(|s| s.events_since(id, 0))
        .map_err(|e| format!("{e:#}"))?;
    let records: Vec<Record> = rows
        .iter()
        .filter_map(|r| Record::from_row(&r.kind, &r.payload_json).ok())
        .collect();
    Ok(skyelab_agent::turn_result::last_turn(&records))
}

/// `read_thread`'s answer: the thread's text since `since_seq` (the end of it, at most [`MAX_READ`]).
pub(super) fn read(store: &SharedStore, thread: &Thread, since_seq: i64) -> Result<Value, String> {
    {
        let rows = lock(store)
            .and_then(|s| s.events_since(thread.id, since_seq))
            .map_err(|e| format!("{e:#}"))?;
        let last_seq = rows.last().map_or(since_seq, |e| e.seq);
        let mut text = Vec::new();
        let mut result = Value::Null;
        for row in &rows {
            match Record::from_row(&row.kind, &row.payload_json) {
                Ok(Record::Agent(Event::Assistant { content })) => {
                    text.extend(content.into_iter().filter_map(|b| match b {
                        Block::Text { text } => Some(text),
                        _ => None,
                    }))
                }
                Ok(Record::Agent(Event::Result {
                    is_error,
                    duration_ms,
                    result: r,
                    ..
                })) => {
                    result = json!({"is_error": is_error, "duration_ms": duration_ms, "result": r})
                }
                _ => {}
            }
        }
        let mut text = text.join("\n\n");
        if text.len() > MAX_READ {
            let cut = text.ceil_char_boundary(text.len() - MAX_READ);
            text = format!("…{}", &text[cut..]);
        }
        Ok(json!({
            "thread_id": thread.id,
            "status": thread.status,
            "last_seq": last_seq,
            "text": text,
            "result": result,
        }))
    }
}

use skyelab_core::delegation::is_busy as busy;

impl Host for AppHost {
    fn call(&self, caller: &Caller, tool: Tool) -> Result<Value, String> {
        self.call_granted(caller, tool, &|| true)
    }

    fn limited(&self, caller: &Caller) -> bool {
        self.outside_rooted(caller.thread_id)
    }

    fn outside_hash(&self, id: &str) -> Option<String> {
        self.client(id).map(|c| c.token_hash)
    }

    fn outside_state(&self, id: &str) -> skyelab_agent::mcp::OutsideState {
        self.state_of(id)
    }

    fn outside_hello(&self, id: &str, client_info: &Value) {
        let reported = match (
            client_info["name"].as_str(),
            client_info["version"].as_str(),
        ) {
            (Some(n), Some(v)) => format!("{n} {v}"),
            (Some(n), None) => n.to_owned(),
            _ => String::new(),
        };
        let _ = self.calls.send(OrchCall::OutsideHello {
            id: id.to_owned(),
            reported: reported.chars().take(128).collect(),
        });
    }

    fn call_outside(
        &self,
        id: &str,
        tool: Tool,
        granted: &dyn Fn() -> bool,
    ) -> Result<Value, String> {
        self.outside_call(id, tool, granted)
    }

    fn call_granted(
        &self,
        caller: &Caller,
        tool: Tool,
        granted: &dyn Fn() -> bool,
    ) -> Result<Value, String> {
        // The grant names the caller's thread and account; both must still agree with the store.
        let me = self
            .store(|s| s.thread(caller.thread_id))?
            .filter(|t| t.account_id == caller.account_id)
            .ok_or("this session's thread is gone or ran under another account")?;
        match tool {
            Tool::ListProjects => {
                let config = self.config()?;
                let projects = self.store(|s| s.list_projects())?;
                let mine: Vec<Value> = projects
                    .iter()
                    .filter(|p| {
                        config
                            .delegation_account(&caller.account_id, &p.path)
                            .is_ok()
                    })
                    .map(|p| json!({"id": p.id, "name": p.name, "path": p.path}))
                    .collect();
                Ok(Value::Array(mine))
            }
            Tool::StartThread {
                project_id,
                prompt,
                worktree,
                request_id,
            } => {
                // The children count is taken on the UI thread, after a retry is matched to its first call.
                let depth = self.depth(&me)?;
                skyelab_core::delegation::check_depth(depth)?;
                let request = StartRequest {
                    caller: caller.clone(),
                    depth,
                    project_id,
                    prompt,
                    worktree,
                    request_id,
                };
                let id = ask(&self.calls, |reply| OrchCall::Start { request, reply })?;
                Ok(json!({"thread_id": id}))
            }
            Tool::ThreadStatus { thread_id } => {
                let t = self.drivable(caller, thread_id)?;
                Ok(json!({
                    "thread_id": t.id,
                    "title": t.title,
                    "status": t.status,
                    "account_id": t.account_id,
                    "project_id": t.project_id,
                    "parent_thread_id": t.parent_thread_id,
                }))
            }
            Tool::ReadThread {
                thread_id,
                since_seq,
            } => {
                let t = self.drivable(caller, thread_id)?;
                self.read(&t, since_seq)
            }
            Tool::SendMessage { thread_id, text } => {
                if thread_id == caller.thread_id {
                    return Err("a thread can't send messages to itself".into());
                }
                self.drivable(caller, thread_id)?;
                ask(&self.calls, |reply| OrchCall::Send {
                    caller: caller.clone(),
                    thread_id,
                    text,
                    reply,
                })?;
                Ok(json!({"ok": true}))
            }
            Tool::Browser(tool) => ask(&self.calls, |reply| OrchCall::Browser {
                caller: caller.clone(),
                tool,
                reply,
            }),
            Tool::Device(tool) => ask(&self.calls, |reply| OrchCall::Device {
                caller: caller.clone(),
                tool,
                reply,
            }),
            Tool::Html(tool) => ask(&self.calls, |reply| OrchCall::Html {
                caller: caller.clone(),
                tool,
                reply,
            }),
            Tool::ListMachines => self.machines(caller),
            Tool::ListThreads { .. } | Tool::InterruptThread { .. } | Tool::StopThread { .. } => {
                Err("that tool is for apps outside SkyeLab".into())
            }
            Tool::Remote { machine, tool } => self.remote(caller, &me, &machine, *tool, granted),
            Tool::WaitThread {
                thread_id,
                timeout_s,
            } => {
                let deadline = Instant::now() + Duration::from_secs(timeout_s);
                loop {
                    if !granted() {
                        return Err(CALLER_GONE.into());
                    }
                    let me = lock(&self.store)
                        .and_then(|s| s.thread(caller.thread_id))
                        .map_err(|e| format!("{e:#}"))?;
                    if !me.is_some_and(|t| skyelab_core::delegation::is_live(&t.status)) {
                        return Err(CALLER_GONE.into());
                    }
                    let t = self.drivable(caller, thread_id)?;
                    let done = !busy(&t.status);
                    if done || Instant::now() >= deadline {
                        let mut out = json!({"thread_id": t.id, "status": t.status, "done": done});
                        // A store read error leaves `turn` out rather than failing the wait.
                        if done && let Ok(Some(turn)) = self.last_turn(t.id) {
                            out["turn"] = json!(turn);
                        }
                        return Ok(out);
                    }
                    std::thread::sleep(Duration::from_millis(250));
                }
            }
        }
    }
}

pub use skyelab_agent::mcp::Grant;

/// What `launch()` needs to give a session the tools.
#[derive(Clone)]
pub struct Tools {
    server: Arc<Server>,
    proxy: Proxy,
}

impl Tools {
    pub fn get(cx: &App) -> Option<Tools> {
        cx.try_global::<Orchestration>().map(|o| Tools {
            server: o.server.clone(),
            proxy: o.proxy.clone(),
        })
    }

    /// Best effort: without a grant the agent still runs, just without SkyeLab's tools.
    pub fn grant(&self, thread_id: i64, account_id: &str) -> Option<Grant> {
        let caller = Caller {
            thread_id,
            account_id: account_id.to_owned(),
        };
        self.server
            .grant(caller, &self.proxy)
            .map_err(|e| {
                eprintln!("skyelab: thread {thread_id} runs without orchestration tools: {e:#}")
            })
            .ok()
    }
}
