//! A store backend whose thread listings can be made to fail, logging every call.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use skyelab_protocol::{ErrorCode, Project, RpcError, Thread, ThreadEvent};

use super::RecordingAgents;
use crate::{Backend, StoreBackend};

/// The store backend, except that the next `fail_lists` thread listings fail. Every call is logged in `asked`.
pub(super) struct Flaky {
    pub(super) inner: StoreBackend<RecordingAgents>,
    pub(super) fail_lists: Arc<AtomicUsize>,
    pub(super) asked: Arc<Mutex<Vec<&'static str>>>,
}

impl Flaky {
    fn ask(&self, call: &'static str) {
        self.asked.lock().expect("asked lock").push(call);
    }
}

impl Backend for Flaky {
    fn list_projects(&self) -> Result<Vec<Project>, RpcError> {
        self.ask("list_projects");
        self.inner.list_projects()
    }
    fn list_threads(&self, project_id: i64) -> Result<Vec<Thread>, RpcError> {
        self.ask("list_threads");
        let failing = self
            .fail_lists
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1));
        if failing.is_ok() {
            return Err(RpcError::new(ErrorCode::Internal, "store busy"));
        }
        self.inner.list_threads(project_id)
    }
    fn thread_events_since(&self, thread_id: i64, seq: i64) -> Result<Vec<ThreadEvent>, RpcError> {
        self.ask("thread_events_since");
        self.inner.thread_events_since(thread_id, seq)
    }
    fn start_thread(&self, project_id: i64, prompt: &str) -> Result<i64, RpcError> {
        self.ask("start_thread");
        self.inner.start_thread(project_id, prompt)
    }
    fn send_message(&self, thread_id: i64, text: &str) -> Result<(), RpcError> {
        self.ask("send_message");
        self.inner.send_message(thread_id, text)
    }
    fn start_thread_with(
        &self,
        project_id: i64,
        prompt: &str,
        options: skyelab_protocol::TurnOptions,
    ) -> Result<i64, RpcError> {
        self.ask("start_thread");
        self.inner.start_thread_with(project_id, prompt, options)
    }
    fn send_message_with(
        &self,
        thread_id: i64,
        text: &str,
        options: skyelab_protocol::TurnOptions,
    ) -> Result<(), RpcError> {
        self.ask("send_message");
        self.inner.send_message_with(thread_id, text, options)
    }
    fn interrupt(&self, thread_id: i64) -> Result<(), RpcError> {
        self.ask("interrupt");
        self.inner.interrupt(thread_id)
    }
    fn answer_permission(
        &self,
        thread_id: i64,
        request_id: &str,
        decision: skyelab_protocol::PermissionAnswer,
    ) -> Result<(), RpcError> {
        self.ask("answer_permission");
        self.inner
            .answer_permission(thread_id, request_id, decision)
    }
    fn answer_questions(
        &self,
        thread_id: i64,
        request_id: &str,
        answers: &[Vec<String>],
    ) -> Result<(), RpcError> {
        self.ask("answer_questions");
        self.inner.answer_questions(thread_id, request_id, answers)
    }
    fn shelve_thread(
        &self,
        thread_id: i64,
        settled: bool,
        snoozed_until: Option<i64>,
    ) -> Result<(), RpcError> {
        self.ask("shelve_thread");
        self.inner.shelve_thread(thread_id, settled, snoozed_until)
    }
    fn subscribe_shell(&self) -> Result<crate::ShellFeed, RpcError> {
        self.ask("subscribe_shell");
        self.inner.subscribe_shell()
    }
    fn resources(&self) -> Option<crate::Resources> {
        self.inner.resources()
    }
    fn terminal_spec(
        &self,
        project_id: i64,
        thread_id: Option<i64>,
        script_id: Option<i64>,
    ) -> Result<crate::TerminalSpec, RpcError> {
        self.ask("terminal_spec");
        self.inner.terminal_spec(project_id, thread_id, script_id)
    }
    fn delegate(
        &self,
        origin: &crate::Origin,
        caller: skyelab_protocol::Delegator,
        op: skyelab_protocol::DelegateOp,
    ) -> Result<serde_json::Value, RpcError> {
        self.ask("delegate");
        self.inner.delegate(origin, caller, op)
    }
    fn git(
        &self,
        at: skyelab_protocol::GitAt,
        op: skyelab_protocol::GitOp,
    ) -> Result<skyelab_protocol::GitReply, RpcError> {
        self.ask("git");
        self.inner.git(at, op)
    }
}
