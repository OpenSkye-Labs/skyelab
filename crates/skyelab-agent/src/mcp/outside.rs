//! The tools an app outside SkyeLab may call, and their input checks: the local thread tools, plus `list_threads`,
//! `interrupt_thread` and `stop_thread`. Never another machine, a browser tab, a device or a visual reply.

use super::Tool;
use super::tools;
use serde_json::{Value, json};

/// An outside `wait_thread` answers within this, before an MCP client's own tool timeout (Codex's is 60 s).
pub const MAX_WAIT_S: u64 = 45;
const LOCAL: [&str; 6] = [
    "list_projects",
    "start_thread",
    "thread_status",
    "read_thread",
    "send_message",
    "wait_thread",
];
/// What a call from a client the user hasn't allowed yet gets.
pub const WAITING: &str = "Waiting for your approval in SkyeLab: a window there asks whether to allow this \
    app (or open Settings → Connected apps). Nothing was done; call again once it is allowed.";
/// What a client SkyeLab doesn't know (revoked, denied) gets, at the handshake or on a call.
pub const GONE: &str = "SkyeLab no longer knows this app: its connection was revoked or denied in \
    SkyeLab. Nothing was done. To connect it again, make a new connection in SkyeLab: Settings → Connected apps.";
/// What a call from a client revoked while it was connected gets.
pub const REVOKED: &str = "SkyeLab no longer allows this app: it was revoked in SkyeLab (Settings → \
    Connected apps). Nothing was done.";
const NOT_HERE: &str = "is not available to apps outside SkyeLab";

/// The local delegation tools, without `machine`: what a thread an outside app started gets.
pub fn local_tools() -> Value {
    Value::Array(local())
}

fn local() -> Vec<Value> {
    let mut out: Vec<Value> = tools::list()
        .as_array()
        .map(|all| {
            all.iter()
                .filter(|t| LOCAL.contains(&t["name"].as_str().unwrap_or("")))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    for tool in &mut out {
        if let Some(props) = tool["inputSchema"]["properties"].as_object_mut() {
            props.remove("machine");
        }
    }
    out
}

/// The outside surface's tool list.
pub fn list() -> Value {
    let thread = json!({"type": "integer", "minimum": 1, "description": "A thread id, from start_thread or list_threads."});
    let mut out = local();
    for tool in &mut out {
        if tool["name"] == "wait_thread" {
            tool["inputSchema"]["properties"]["timeout_s"]["maximum"] = json!(MAX_WAIT_S);
            tool["description"] = json!(format!(
                "Wait until the thread finishes its turn, or timeout_s (at most {MAX_WAIT_S}) passes; call again \
                 until done. Once done, `turn` gives its last finished turn: is_error, summary, duration_ms, \
                 cost_usd and files_changed."
            ));
        }
    }
    out.extend([
        json!({
            "name": "list_threads",
            "description": "The threads you started, newest first, with their status. Optionally in one project.",
            "inputSchema": {"type": "object", "properties": {
                "project_id": {"type": "integer", "minimum": 1, "description": "A project id from list_projects."}}},
        }),
        json!({
            "name": "interrupt_thread",
            "description": "End the thread's running turn (a thread still starting is stopped). Its agent stays up.",
            "inputSchema": {"type": "object", "properties": {"thread_id": thread}, "required": ["thread_id"]},
        }),
        json!({
            "name": "stop_thread",
            "description": "Stop the thread's agent, as the Stop button does. It can't be sent to afterwards.",
            "inputSchema": {"type": "object", "properties": {"thread_id": thread}, "required": ["thread_id"]},
        }),
    ]);
    Value::Array(out)
}

/// Parses an outside `tools/call`. In-app tools are refused by name.
pub fn parse(name: &str, args: &Value) -> Result<Tool, String> {
    if args.get("machine").is_some() {
        return Err(format!(
            "`machine` {NOT_HERE}: they reach this machine only"
        ));
    }
    let thread_id = || {
        args.get("thread_id")
            .and_then(Value::as_i64)
            .filter(|n| *n > 0)
            .ok_or_else(|| "thread_id must be a positive integer".to_owned())
    };
    match name {
        "list_threads" => Ok(Tool::ListThreads {
            project_id: match args.get("project_id") {
                None | Some(Value::Null) => None,
                Some(v) => Some(
                    v.as_i64()
                        .filter(|n| *n > 0)
                        .ok_or("project_id must be a positive integer")?,
                ),
            },
        }),
        "interrupt_thread" => Ok(Tool::InterruptThread {
            thread_id: thread_id()?,
        }),
        "stop_thread" => Ok(Tool::StopThread {
            thread_id: thread_id()?,
        }),
        "wait_thread" => match tools::parse(name, args)? {
            Tool::WaitThread { timeout_s, .. } if timeout_s > MAX_WAIT_S => Err(format!(
                "timeout_s must be an integer from 1 to {MAX_WAIT_S}; call wait_thread again until done"
            )),
            tool => Ok(tool),
        },
        n if LOCAL.contains(&n) => tools::parse(n, args),
        n if in_app_only(n) => Err(format!("{n} {NOT_HERE}")),
        other => Err(format!("unknown tool '{other}'")),
    }
}

/// Whether `name` is one of the in-app tools an outside caller (or a thread it started) never gets.
pub fn in_app_only(name: &str) -> bool {
    name == "list_machines"
        || ["browser_", "device_", "html_"]
            .iter()
            .any(|p| name.starts_with(p))
}

/// What an outside app is told about the tools at `initialize`.
pub const INSTRUCTIONS: &str = "Start and drive SkyeLab threads on this machine. You act for one account: \
    list_projects shows the projects bound to it, and start_thread runs there under that account (an unbound \
    folder is refused; SkyeLab never picks an account). Loop: start_thread (pass a request_id), wait_thread until \
    done (it answers within 45 s; call again), read_thread for its text, send_message for a follow-up, \
    stop_thread when finished. A thread runs in Ask mode, so it may wait for the user to answer a permission in \
    SkyeLab. You reach only the threads you started (list_threads).";
