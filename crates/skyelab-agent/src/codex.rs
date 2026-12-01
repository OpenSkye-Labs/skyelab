//! Codex: `codex app-server` over stdio, JSON-RPC one message per line (no `"jsonrpc"` field). One process
//! holds the thread: `thread/start` (or `thread/resume`), then a `turn/start` per prompt and `turn/interrupt`.
//! [`Codex`] is the client's state; it maps the server's notifications onto [`Event`], so the rest of
//! SkyeLab sees the same stream as from `claude`.

use crate::{Decision, DeltaKind, Event, Mode, Usage};
#[path = "codex_allow.rs"]
mod allow;
#[path = "codex_config.rs"]
mod config;
#[path = "codex_items.rs"]
mod items;
#[cfg(test)]
use config::main_repo;
pub(crate) use config::{args, mcp_servers, policy};
pub(crate) use items::rate_limit;
use items::{NOISE, answer, completed, delta, failed, file_changes, plan, started};
use serde_json::{Value, json};
use std::collections::{BTreeMap, VecDeque};
use std::path::Path;

/// Client state for one app-server process.
pub(crate) struct Codex {
    next_id: u64,
    start_id: u64,
    thread_id: Option<String>,
    turn_id: Option<String>,
    /// The `turn/start` request still waiting for its answer.
    turn_req: Option<u64>,
    /// A turn was requested or runs: prompts queue behind it, like `claude`'s.
    busy: bool,
    interrupt_wanted: bool,
    /// Each waiting prompt's `input` items, and whether a finished turn already answered it (a steer refused late).
    queue: VecDeque<(Value, bool)>,
    /// What the running turn's `turn/completed` answers: its own prompt (unless already answered) and the steers.
    /// `None` for a turn this client didn't start, which answers one prompt.
    answers: Option<u32>,
    /// `turn/steer` requests not answered yet: (request id, turn it targeted, input).
    steers: Vec<(u64, String, Value)>,
    pub(crate) pick: Pick,
    last_text: Option<String>,
    /// Why codex refused to open the thread. Every later prompt fails with it instead of waiting forever.
    closed: Option<String>,
    /// Opened with `thread/resume`: a refusal can mean the thread is gone.
    resuming: bool,
    /// Approval requests waiting for an answer: our id → codex's JSON-RPC request id.
    asks: BTreeMap<String, Value>,
    /// The asks that are user-input requests: our id → the ids of their questions, in order.
    questions: BTreeMap<String, Vec<String>>,
    /// Commands running, by item id, and when each started: what Stop ends if codex leaves them running.
    commands: BTreeMap<String, std::time::SystemTime>,
    /// Each running file change's edits (path, kind, diff), by item id: its approval request names only the item.
    patches: BTreeMap<String, Value>,
    /// The thread's token totals so far, and what they were when the running turn started.
    tokens: Option<Usage>,
    /// The thread's totals when the running turn began; unknown until a reading arrives.
    turn_base: Option<Usage>,
    /// A mode picked after the thread opened, sent with the next `turn/start`.
    mode_change: Option<Mode>,
    /// The mode the `turn/start` in flight carries, put back if codex refuses that turn.
    mode_sent: Option<Mode>,
    /// The thread's own allows, which SkyeLab answers by.
    allow: allow::ThreadAllow,
    /// Starts every ask id, new per process (see `claude::Book`).
    pub(crate) nonce: String,
    /// The thread's model, as codex opened it: a collaboration mode must name one.
    model: Option<String>,
    /// A turn asked for Codex's Plan: from then on every turn names its mode, so leaving Plan clears it.
    planned: bool,
}

impl Codex {
    /// The state, and the lines that open the thread: `initialize`, then `thread/start` or `thread/resume`.
    /// Approvals and the sandbox follow `mode`; an approval request arrives as [`Event::Permission`].
    pub(crate) fn new(
        dir: &Path,
        resume: Option<&str>,
        mcp: Option<Value>,
        mode: Mode,
        pick: Pick,
    ) -> (Self, Vec<String>) {
        let mut c = Codex {
            next_id: 0,
            start_id: 0,
            thread_id: None,
            turn_id: None,
            turn_req: None,
            busy: false,
            interrupt_wanted: false,
            queue: VecDeque::new(),
            answers: None,
            steers: Vec::new(),
            pick,
            last_text: None,
            closed: None,
            asks: BTreeMap::new(),
            questions: BTreeMap::new(),
            patches: BTreeMap::new(),
            commands: BTreeMap::new(),
            tokens: None,
            turn_base: None,
            mode_change: None,
            mode_sent: None,
            nonce: String::new(),
            model: None,
            planned: false,
            resuming: resume.is_some(),
            allow: allow::ThreadAllow::new(dir, mode),
        };
        let init = c.request("initialize", initialize_params());
        let initialized = json!({ "method": "initialized", "params": {} }).to_string();
        let (approval, sandbox) = policy(mode);
        let mut params = json!({
            "cwd": dir,
            "approvalPolicy": approval,
            "sandbox": sandbox,
            "config": mcp,
        });
        if let Some(model) = &c.pick.model {
            params["model"] = json!(model);
        }
        let method = match resume {
            Some(id) => {
                params["threadId"] = json!(id);
                "thread/resume"
            }
            None => "thread/start",
        };
        c.start_id = c.next_id;
        let start = c.request(method, params);
        (c, vec![init, initialized, start])
    }

    fn request(&mut self, method: &str, params: Value) -> String {
        let id = self.next_id;
        self.next_id += 1;
        json!({ "id": id, "method": method, "params": params }).to_string()
    }

    /// Starts the next queued turn once the thread is open and no turn runs.
    fn pump(&mut self) -> Vec<String> {
        let (Some(thread), false) = (self.thread_id.clone(), self.busy) else {
            return Vec::new();
        };
        let Some((input, answered)) = self.queue.pop_front() else {
            return Vec::new();
        };
        self.busy = true;
        self.answers = Some(u32::from(!answered));
        self.turn_req = Some(self.next_id);
        let mut params = json!({ "threadId": thread, "input": input });
        if let Some(model) = &self.pick.model {
            params["model"] = json!(model);
        }
        if let Some(effort) = &self.pick.effort {
            params["effort"] = json!(effort);
        }
        self.mode_sent = self.mode_change;
        if let Some(mode) = self.mode_change.take() {
            // Overrides stick for this turn and the ones after it.
            let (approval, sandbox) = policy(mode);
            params["approvalPolicy"] = json!(approval);
            params["sandboxPolicy"] = items::sandbox_policy(sandbox);
        }
        // Codex's own Plan, which ends on a proposed plan (a `plan` item), as T3 asks for it.
        let plan = self.allow.picked == Mode::Plan;
        let model = self.pick.model.clone().or_else(|| self.model.clone());
        if let Some(model) = model.filter(|_| plan || self.planned) {
            self.planned = true;
            params["collaborationMode"] = json!({
                "mode": if plan { "plan" } else { "default" },
                "settings": { "model": model, "reasoning_effort": self.pick.effort },
            });
        }
        vec![self.request("turn/start", params)]
    }

    pub(crate) fn set_mode(&mut self, mode: Mode) {
        self.mode_change = Some(mode);
        self.allow.picked = mode;
    }

    /// Stops the running turn; before its id is known, as soon as it is.
    pub(crate) fn interrupt(&mut self) -> Vec<String> {
        match (self.thread_id.clone(), self.turn_id.clone()) {
            (Some(thread), Some(turn)) => {
                self.interrupt_wanted = false;
                vec![self.request(
                    "turn/interrupt",
                    json!({ "threadId": thread, "turnId": turn }),
                )]
            }
            _ => {
                // A prompt waiting for the thread to open is the turn the user means to stop.
                self.interrupt_wanted = self.busy || !self.queue.is_empty();
                Vec::new()
            }
        }
    }

    /// When the oldest command still running started (`None` with none running).
    pub(crate) fn commands_since(&self) -> Option<std::time::SystemTime> {
        self.commands.values().min().copied()
    }

    fn turn_known(&mut self, id: Option<&str>) -> Vec<String> {
        if self.turn_id.is_none() {
            self.turn_id = id.map(str::to_owned);
        }
        if self.interrupt_wanted {
            self.interrupt()
        } else {
            Vec::new()
        }
    }

    /// One line from codex: the events it means, and the lines to write back.
    #[cfg_attr(feature = "hotpath", hotpath::measure)]
    pub(crate) fn on_line(&mut self, v: Value) -> (Vec<Event>, Vec<String>) {
        let method = v["method"].as_str().map(str::to_owned);
        match (method, v.get("id").filter(|id| !id.is_null()).cloned()) {
            (Some(method), Some(id)) => self.on_request(&method, id, &v["params"]),
            (None, Some(id)) => self.on_response(id.as_u64(), &v),
            (Some(method), None) => self.on_notification(&method, v),
            (None, None) => (vec![Event::Unknown(v)], Vec::new()),
        }
    }

    fn on_response(&mut self, id: Option<u64>, v: &Value) -> (Vec<Event>, Vec<String>) {
        let error = v["error"]["message"].as_str().map(str::to_owned);
        if id == Some(self.start_id) {
            return match (error, v["result"]["thread"]["id"].as_str()) {
                (None, Some(thread)) => {
                    self.thread_id = Some(thread.to_owned());
                    let model = v["result"]["model"].as_str().unwrap_or_default();
                    self.model = Some(model.to_owned()).filter(|m| !m.is_empty());
                    let init = Event::Init {
                        session_id: thread.to_owned(),
                        model: model.to_owned(),
                    };
                    (vec![init], self.pump())
                }
                (error, _) => {
                    let why = error.unwrap_or_else(|| "codex opened no thread".into());
                    // The Result below answers every prompt that was waiting for the thread.
                    let waiting = self.queue.len().max(1); // the launch's own prompt, at least
                    self.queue.clear();
                    self.closed = Some(why.clone());
                    let gone = self.resuming && crate::event::codex_thread_gone(&why);
                    let mut result = failed(why);
                    if let Event::Result { prompts, .. } = &mut result {
                        *prompts = u32::try_from(waiting).unwrap_or(u32::MAX);
                    }
                    let events = if gone {
                        vec![Event::SessionGone, result]
                    } else {
                        vec![result]
                    };
                    (events, Vec::new())
                }
            };
        }
        if let Some(reply) = self.on_steer_reply(id, error.is_some()) {
            return reply;
        }
        if id.is_none() || id != self.turn_req {
            return (Vec::new(), Vec::new());
        }
        self.turn_req = None;
        match error {
            None => {
                // The turn runs with the mode it carried, if any (a refused one never applied it).
                if let Some(mode) = self.mode_sent {
                    self.allow.running = mode;
                }
                let turn = v["result"]["turn"]["id"].as_str();
                (Vec::new(), self.turn_known(turn))
            }
            Some(e) => {
                self.end_turn();
                // Refused, so its mode change never applied: the next turn carries it.
                self.mode_change = self.mode_change.or(self.mode_sent.take());
                let mut result = failed(e);
                if let Event::Result { prompts, .. } = &mut result {
                    *prompts = self.answers.take().unwrap_or(1);
                }
                (vec![result], self.pump())
            }
        }
    }

    fn end_turn(&mut self) {
        (self.busy, self.turn_id, self.interrupt_wanted) = (false, None, false);
    }

    fn on_notification(&mut self, method: &str, v: Value) -> (Vec<Event>, Vec<String>) {
        let p = &v["params"];
        match method {
            "turn/started" => {
                self.turn_base = self.tokens;
                self.commands.clear();
                (Vec::new(), self.turn_known(p["turn"]["id"].as_str()))
            }
            "turn/completed" => {
                let turn = &p["turn"];
                let ok = turn["status"] == "completed";
                let text = self.last_text.take();
                let result = Event::Result {
                    is_error: !ok,
                    duration_ms: turn["durationMs"].as_u64().unwrap_or_default(),
                    total_cost_usd: 0.0,
                    prompts: self.answers.take().unwrap_or(1),
                    usage: self.tokens.zip(self.turn_base).map(|(t, base)| Usage {
                        input: t.input.saturating_sub(base.input),
                        output: t.output.saturating_sub(base.output),
                    }),
                    // A stop reads `interrupted` whatever error rode along with it.
                    result: if turn["status"] == "interrupted" {
                        Some("interrupted".to_owned())
                    } else {
                        turn["error"]["message"]
                            .as_str()
                            .map(str::to_owned)
                            .or(if ok {
                                text
                            } else {
                                turn["status"].as_str().map(str::to_owned)
                            })
                    },
                    turn_cost_usd: None,
                };
                self.end_turn();
                let mut events = self.withdraw_all();
                events.push(result);
                (events, self.pump())
            }
            "serverRequest/resolved" => {
                let id = format!("{}codex-{}", self.nonce, p["requestId"]);
                self.questions.remove(&id);
                self.allow.forget(&id);
                let events = self.asks.remove(&id).map(|_| Event::PermissionResolved {
                    id,
                    decision: Decision::Withdrawn,
                    rule: None,
                    answers: None,
                });
                (events.into_iter().collect(), Vec::new())
            }
            "item/started" => {
                let item = &p["item"];
                if let Some((id, changes)) = file_changes(item) {
                    self.patches.insert(id, changes);
                }
                if item["type"] == "commandExecution"
                    && let Some(id) = item["id"].as_str()
                {
                    self.commands
                        .insert(id.to_owned(), std::time::SystemTime::now());
                }
                (started(item).into_iter().collect(), Vec::new())
            }
            "item/completed" => {
                let item = &p["item"];
                if let Some(id) = item["id"].as_str() {
                    self.patches.remove(id);
                    self.commands.remove(id);
                }
                if item["type"] == "agentMessage" {
                    self.last_text = item["text"].as_str().map(str::to_owned);
                }
                // The proposed plan Codex's Plan ends on: a plan card, settled as Antigravity's is (no request waits).
                if item["type"] == "plan"
                    && let Some(text) = item["text"].as_str().filter(|t| !t.trim().is_empty())
                {
                    let id = format!(
                        "{}codex-plan-{}",
                        self.nonce,
                        item["id"].as_str().unwrap_or("plan")
                    );
                    let input = json!({ "plan": text, "artifact": null });
                    let tool = crate::PLAN_TOOL.to_owned();
                    return (vec![Event::Permission { id, tool, input }], Vec::new());
                }
                (completed(item, &v).into_iter().collect(), Vec::new())
            }
            // A subagent's thread streams and counts on its own; only this thread's go to this timeline.
            "item/agentMessage/delta"
            | "item/reasoning/summaryTextDelta"
            | "thread/tokenUsage/updated"
            | "turn/plan/updated"
                if p["threadId"]
                    .as_str()
                    .is_some_and(|t| Some(t) != self.thread_id.as_deref()) =>
            {
                (Vec::new(), Vec::new())
            }
            "item/agentMessage/delta" => (delta(DeltaKind::Text, p), Vec::new()),
            "item/reasoning/summaryTextDelta" => (delta(DeltaKind::Thinking, p), Vec::new()),
            "thread/tokenUsage/updated" => {
                if let Some(total) = tokens::reading(&p["tokenUsage"], &mut self.turn_base) {
                    self.tokens = Some(total);
                }
                (
                    tokens::context(&p["tokenUsage"]).into_iter().collect(),
                    Vec::new(),
                )
            }
            "turn/plan/updated" => (plan(p).into_iter().collect(), Vec::new()),
            // Before the thread opens its id is unknown, so a hook then is taken as this thread's.
            "hook/started" | "hook/completed"
                if p["threadId"]
                    .as_str()
                    .is_none_or(|t| self.thread_id.as_deref().is_none_or(|own| own == t)) =>
            {
                (items::hook(&p["run"]).into_iter().collect(), Vec::new())
            }
            "hook/started" | "hook/completed" => (Vec::new(), Vec::new()),
            "account/rateLimits/updated" if p["rateLimits"].is_object() => {
                (rate_limit(&p["rateLimits"]), Vec::new())
            }
            "mcpServer/startupStatus/updated" => {
                (items::mcp_status(p).into_iter().collect(), Vec::new())
            }
            // Streaming deltas and status chatter: the completed items carry what matters.
            m if NOISE.iter().any(|n| m.starts_with(n)) => (Vec::new(), Vec::new()),
            _ => (vec![Event::Unknown(v)], Vec::new()),
        }
    }
}

#[path = "codex_tokens.rs"]
mod tokens;

#[path = "codex_steer.rs"]
mod steer;
pub(crate) use steer::{Pick, initialize_params};

#[cfg(test)]
#[path = "codex_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "codex_stream_tests.rs"]
mod stream_tests;

#[cfg(test)]
#[path = "context_stream_test.rs"]
mod context_stream_test;

#[cfg(test)]
#[path = "codex_hook_tests.rs"]
mod hook_tests;

#[cfg(test)]
#[path = "codex_allow_tests.rs"]
mod allow_tests;

#[path = "codex_asks.rs"]
mod asks;

#[cfg(test)]
#[path = "codex_mcp_auth_test.rs"]
mod mcp_auth_test;

#[cfg(test)]
#[path = "codex_stop_test.rs"]
mod stop_test;

#[cfg(test)]
#[path = "codex_plan_tests.rs"]
mod plan_tests;
