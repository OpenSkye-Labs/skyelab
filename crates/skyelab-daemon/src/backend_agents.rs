//! What the app runs for the daemon: agents, and everything that needs this machine's accounts.

use std::path::Path;

use serde_json::Value;
use skyelab_protocol::{
    DelegateOp, Delegator, GitOp, GitReply, PermissionAnswer, Project, RpcError, TurnOptions,
};

use crate::Origin;
use crate::not_wired::{NotWired, no_options};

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
    /// The diff, branch, commit, push, pull or PR of `dir` (1.12), a folder the daemon checked: the thread's
    /// (`thread_id`) or, for a read before a thread exists, its project's. Writes always name a thread, whose
    /// recorded account the app checks against the folder's binding here, as its own Changes tab does.
    fn git(&self, _thread_id: Option<i64>, _dir: &Path, _op: GitOp) -> Result<GitReply, RpcError> {
        NotWired::err()
    }
}
