//! The app's answers to an outside client's calls, on the server's connection thread: reads against the store and
//! the current accounts, and the rest sent to the UI thread (`outside_mcp`). A client reaches only threads it
//! started, still under its account and in a folder still bound to it.

use super::orchestrate::{AppHost, OrchCall, ask, last_turn, read};
use super::outside_mcp::{OUTSIDE_NODE, OutsideOp, REVOKED, allowed, lock_clients};
use serde_json::{Value, json};
use skyelab_agent::mcp::{OutsideState, Tool};
use skyelab_core::outside_clients::{self as clients, OutsideClient};
use skyelab_store::Thread;
use std::time::{Duration, Instant};

/// A parent chain longer than this is broken data.
const MAX_CHAIN: u32 = 16;

impl AppHost {
    pub(super) fn client(&self, id: &str) -> Option<OutsideClient> {
        let live = self.outside.as_ref()?;
        let client = lock_clients(&live.clients).find(id).cloned()?;
        // A client whose account is gone acts for nothing, even before the next accounts save prunes it.
        let config = self.config().ok()?;
        config
            .accounts
            .iter()
            .any(|a| a.id == client.account)
            .then_some(client)
    }

    pub(super) fn state_of(&self, id: &str) -> OutsideState {
        match self.client(id) {
            Some(c) if c.approved => OutsideState::Allowed,
            Some(_) => OutsideState::Waiting,
            None => OutsideState::Gone,
        }
    }

    /// Whether `thread` or an ancestor was started by an outside app; also true when its rows can't be read or the
    /// chain is broken (the smaller tool set is the safe side).
    pub(super) fn outside_rooted(&self, thread: i64) -> bool {
        let mut at = Some(thread);
        for _ in 0..MAX_CHAIN {
            let Some(id) = at else { return false };
            let Ok((row, from)) = self.store(|s| Ok((s.thread(id)?, s.delegated_from(id)?))) else {
                return true; // unreadable: the smaller tool set
            };
            if from.is_some_and(|o| o.origin_node == OUTSIDE_NODE) {
                return true;
            }
            at = row.and_then(|t| t.parent_thread_id);
        }
        true
    }

    /// Thread `id` if `client` started it and it is still under its account, in a folder still bound to it.
    fn reach(&self, client: &OutsideClient, id: i64) -> Result<Thread, String> {
        let unreachable = || format!("no thread {id} you started");
        let (thread, from, project) = self.store(|s| {
            let thread = s.thread(id)?;
            let project = match &thread {
                Some(t) => s.project(t.project_id)?,
                None => None,
            };
            Ok((thread, s.delegated_from(id)?, project))
        })?;
        let (Some(thread), Some(from), Some(project)) = (thread, from, project) else {
            return Err(unreachable());
        };
        let mine = from.origin_node == OUTSIDE_NODE
            && from.origin_store == client.id
            && from.parent_thread_id == 0
            && from.origin_account == client.account
            && thread.account_id == client.account;
        if !mine {
            return Err(unreachable());
        }
        clients::check_target(&self.config()?, &client.account, &project.path)
            .map_err(|why| format!("thread {id}: {why}"))?;
        Ok(thread)
    }

    pub(super) fn outside_call(
        &self,
        id: &str,
        tool: Tool,
        granted: &dyn Fn() -> bool,
    ) -> Result<Value, String> {
        let client = self.client(id).filter(|c| c.approved).ok_or(REVOKED)?;
        let live = self.outside.as_ref().ok_or(REVOKED)?;
        let ui = |op: OutsideOp| {
            let client = client.clone();
            ask(&self.calls, |reply| OrchCall::Outside { client, op, reply })
        };
        match tool {
            Tool::ListProjects => {
                let config = self.config()?;
                let projects = self.store(|s| s.list_projects())?;
                Ok(Value::Array(
                    projects
                        .iter()
                        .filter(|p| {
                            clients::check_target(&config, &client.account, &p.path).is_ok()
                        })
                        .map(|p| json!({"id": p.id, "name": p.name, "path": p.path}))
                        .collect(),
                ))
            }
            Tool::ListThreads { project_id } => {
                let ids =
                    self.store(|s| s.delegated_statuses(OUTSIDE_NODE, Some((&client.id, 0))))?;
                let mut threads: Vec<Value> = ids
                    .into_iter()
                    .filter_map(|(tid, _)| self.reach(&client, tid).ok())
                    .filter(|t| project_id.is_none_or(|p| p == t.project_id))
                    .map(|t| {
                        json!({"thread_id": t.id, "title": t.title, "status": t.status, "project_id": t.project_id,
                               "updated_at": t.updated_at})
                    })
                    .collect();
                threads.reverse();
                Ok(json!({"threads": threads}))
            }
            Tool::StartThread {
                project_id,
                prompt,
                worktree,
                request_id,
            } => ui(OutsideOp::Start {
                project_id,
                prompt,
                worktree,
                request_id,
            }),
            Tool::ThreadStatus { thread_id } => {
                let t = self.reach(&client, thread_id)?;
                Ok(
                    json!({"thread_id": t.id, "title": t.title, "status": t.status, "account_id": t.account_id,
                          "project_id": t.project_id}),
                )
            }
            Tool::ReadThread {
                thread_id,
                since_seq,
            } => {
                let t = self.reach(&client, thread_id)?;
                read(&self.store, &t, since_seq)
            }
            Tool::SendMessage { thread_id, text } => {
                self.reach(&client, thread_id)?;
                ui(OutsideOp::Send { thread_id, text })
            }
            Tool::InterruptThread { thread_id } => {
                self.reach(&client, thread_id)?;
                ui(OutsideOp::Interrupt { thread_id })
            }
            Tool::StopThread { thread_id } => {
                self.reach(&client, thread_id)?;
                ui(OutsideOp::Stop { thread_id })
            }
            Tool::WaitThread {
                thread_id,
                timeout_s,
            } => {
                let deadline = Instant::now() + Duration::from_secs(timeout_s);
                loop {
                    if !granted() || allowed(live, &client.id, &client.account).is_none() {
                        return Err(REVOKED.into());
                    }
                    let t = self.reach(&client, thread_id)?;
                    let done = !skyelab_core::delegation::is_busy(&t.status);
                    if done || Instant::now() >= deadline {
                        let mut out = json!({"thread_id": t.id, "status": t.status, "done": done});
                        if done && let Ok(Some(turn)) = last_turn(&self.store, t.id) {
                            out["turn"] = json!(turn);
                        }
                        return Ok(out);
                    }
                    std::thread::sleep(Duration::from_millis(250));
                }
            }
            _ => Err("that tool is not available to apps outside SkyeLab".into()),
        }
    }
}
