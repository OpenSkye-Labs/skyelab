//! The daemon's agent calls, forwarded to the UI thread so they run through the thread view's own launch path.

use skyelab_daemon::{Agents, CallGate};
use skyelab_protocol::{ErrorCode, PermissionAnswer, RpcError, TurnOptions};
use std::time::Duration;

pub type Reply<T> = flume::Sender<Result<T, RpcError>>;

/// Most messages waiting in a thread's queue (a Cursor turn queues every follow-up) that another machine may add to.
pub(crate) const MAX_OUTSIDE_QUEUED: usize = 16;

/// `gate` is the daemon call's: cancelled once its device is revoked or disconnected.
pub enum RemoteCall {
    Start {
        project_id: i64,
        prompt: String,
        /// The client's model, effort, mode and attachments (1.10), checked by the workspace.
        options: TurnOptions,
        reply: Reply<i64>,
        gate: CallGate,
    },
    Send {
        thread_id: i64,
        text: String,
        options: TurnOptions,
        reply: Reply<()>,
        gate: CallGate,
    },
    Interrupt {
        thread_id: i64,
        reply: Reply<()>,
        gate: CallGate,
    },
    Answer {
        thread_id: i64,
        request_id: String,
        decision: PermissionAnswer,
        reply: Reply<()>,
        gate: CallGate,
    },
    Questions {
        thread_id: i64,
        request_id: String,
        answers: Vec<Vec<String>>,
        reply: Reply<()>,
        gate: CallGate,
    },
    /// An agent on another machine delegating here (1.8), from `origin` as the connection proved it.
    Delegate {
        call: Box<(
            skyelab_daemon::Origin,
            skyelab_protocol::Delegator,
            skyelab_protocol::DelegateOp,
        )>,
        reply: Reply<serde_json::Value>,
        gate: CallGate,
    },
    /// Adds a folder (links followed already) as a project bound to an account (protocol 1.11).
    AddProject {
        dir: std::path::PathBuf,
        account: Option<String>,
        reply: Reply<skyelab_protocol::Project>,
        gate: CallGate,
    },
    /// A folder's diff, branch or a git action there (protocol 1.12): the daemon checked `dir`.
    Git {
        thread_id: Option<i64>,
        dir: std::path::PathBuf,
        op: skyelab_protocol::GitOp,
        reply: Reply<skyelab_protocol::GitReply>,
        gate: CallGate,
    },
    /// Settled, snoozed until a time, or neither (protocol 1.6).
    Shelve {
        thread_id: i64,
        settled: bool,
        snoozed_until: Option<i64>,
        reply: Reply<()>,
        gate: CallGate,
    },
}

impl RemoteCall {
    /// Its client stopped waiting (timed out, the daemon went away, or its device was revoked or disconnected).
    /// Running it now would surprise them, or let a device in after the user cut it off.
    pub fn abandoned(&self) -> bool {
        match self {
            RemoteCall::Start { reply, gate, .. } => reply.is_disconnected() || gate.cancelled(),
            RemoteCall::Delegate { reply, gate, .. } => reply.is_disconnected() || gate.cancelled(),
            RemoteCall::AddProject { reply, gate, .. } => {
                reply.is_disconnected() || gate.cancelled()
            }
            RemoteCall::Git { reply, gate, .. } => reply.is_disconnected() || gate.cancelled(),
            RemoteCall::Send { reply, gate, .. }
            | RemoteCall::Interrupt { reply, gate, .. }
            | RemoteCall::Answer { reply, gate, .. }
            | RemoteCall::Questions { reply, gate, .. }
            | RemoteCall::Shelve { reply, gate, .. } => reply.is_disconnected() || gate.cancelled(),
        }
    }

    pub fn refuse(self, error: RpcError) {
        // A send fails only if the client stopped waiting, and then there's nobody to tell.
        match self {
            RemoteCall::Start { reply, .. } => _ = reply.send(Err(error)),
            RemoteCall::Delegate { reply, .. } => _ = reply.send(Err(error)),
            RemoteCall::AddProject { reply, .. } => _ = reply.send(Err(error)),
            RemoteCall::Git { reply, .. } => _ = reply.send(Err(error)),
            RemoteCall::Send { reply, .. }
            | RemoteCall::Interrupt { reply, .. }
            | RemoteCall::Answer { reply, .. }
            | RemoteCall::Questions { reply, .. }
            | RemoteCall::Shelve { reply, .. } => _ = reply.send(Err(error)),
        }
    }
}

/// The daemon's [`Agents`], answered by the Workspace on the UI thread.
pub struct UiAgents {
    calls: flume::Sender<RemoteCall>,
}

const REPLY_TIMEOUT: Duration = Duration::from_secs(30);
/// A push, pull or PR talks to GitHub and may run hooks: it gets longer than a UI answer, as long as a client waits.
const GIT_TIMEOUT: Duration = skyelab_protocol::GIT_WRITE_TIMEOUT;
/// How often a waiting call checks whether its device was cut off, so its daemon thread is freed soon after.
const GATE_POLL: Duration = Duration::from_millis(50);

impl UiAgents {
    /// The receiver goes to `Workspace::set_remote`.
    pub fn new() -> (Self, flume::Receiver<RemoteCall>) {
        let (calls, rx) = flume::unbounded();
        (Self { calls }, rx)
    }

    fn ask<T>(&self, make: impl FnOnce(Reply<T>, CallGate) -> RemoteCall) -> Result<T, RpcError> {
        self.ask_within(REPLY_TIMEOUT, make)
    }

    fn ask_within<T>(
        &self,
        timeout: Duration,
        make: impl FnOnce(Reply<T>, CallGate) -> RemoteCall,
    ) -> Result<T, RpcError> {
        let gate = CallGate::current();
        let (reply, answer) = flume::bounded(1);
        if self.calls.send(make(reply, gate.clone())).is_err() {
            return Err(internal("the app is closing"));
        }
        // Dropping `answer` (returning) marks the call abandoned, so the app won't run it later.
        let deadline = std::time::Instant::now() + timeout;
        loop {
            match answer.recv_timeout(GATE_POLL) {
                Ok(result) => return result,
                Err(flume::RecvTimeoutError::Disconnected) => {
                    return Err(internal("the app is closing"));
                }
                Err(flume::RecvTimeoutError::Timeout) if gate.cancelled() => {
                    return Err(RpcError::new(
                        ErrorCode::NotApproved,
                        "this device was cut off",
                    ));
                }
                Err(flume::RecvTimeoutError::Timeout) if std::time::Instant::now() >= deadline => {
                    return Err(internal("the app did not answer in time"));
                }
                Err(flume::RecvTimeoutError::Timeout) => {}
            }
        }
    }
}

pub(crate) fn internal(message: &str) -> RpcError {
    RpcError::new(ErrorCode::Internal, message)
}

impl Agents for UiAgents {
    fn start_thread(&self, project_id: i64, prompt: &str) -> Result<i64, RpcError> {
        self.start_thread_with(project_id, prompt, TurnOptions::default())
    }

    fn send_message(&self, thread_id: i64, text: &str) -> Result<(), RpcError> {
        self.send_message_with(thread_id, text, TurnOptions::default())
    }

    fn start_thread_with(
        &self,
        project_id: i64,
        prompt: &str,
        options: TurnOptions,
    ) -> Result<i64, RpcError> {
        let prompt = prompt.to_owned();
        self.ask(|reply, gate| RemoteCall::Start {
            project_id,
            prompt,
            options,
            reply,
            gate,
        })
    }

    fn send_message_with(
        &self,
        thread_id: i64,
        text: &str,
        options: TurnOptions,
    ) -> Result<(), RpcError> {
        let text = text.to_owned();
        self.ask(|reply, gate| RemoteCall::Send {
            thread_id,
            text,
            options,
            reply,
            gate,
        })
    }

    fn interrupt(&self, thread_id: i64) -> Result<(), RpcError> {
        self.ask(|reply, gate| RemoteCall::Interrupt {
            thread_id,
            reply,
            gate,
        })
    }

    fn answer_permission(
        &self,
        thread_id: i64,
        request_id: &str,
        decision: PermissionAnswer,
    ) -> Result<(), RpcError> {
        let request_id = request_id.to_owned();
        self.ask(|reply, gate| RemoteCall::Answer {
            thread_id,
            request_id,
            decision,
            reply,
            gate,
        })
    }

    fn answer_questions(
        &self,
        thread_id: i64,
        request_id: &str,
        answers: &[Vec<String>],
    ) -> Result<(), RpcError> {
        let (request_id, answers) = (request_id.to_owned(), answers.to_vec());
        self.ask(|reply, gate| RemoteCall::Questions {
            thread_id,
            request_id,
            answers,
            reply,
            gate,
        })
    }

    fn delegate(
        &self,
        origin: &skyelab_daemon::Origin,
        caller: skyelab_protocol::Delegator,
        op: skyelab_protocol::DelegateOp,
    ) -> Result<serde_json::Value, RpcError> {
        let origin = origin.clone();
        self.ask(|reply, gate| RemoteCall::Delegate {
            call: Box::new((origin, caller, op)),
            reply,
            gate,
        })
    }

    fn add_project(
        &self,
        dir: &std::path::Path,
        account: Option<&str>,
    ) -> Result<skyelab_protocol::Project, RpcError> {
        let (dir, account) = (dir.to_owned(), account.map(str::to_owned));
        self.ask(|reply, gate| RemoteCall::AddProject {
            dir,
            account,
            reply,
            gate,
        })
    }

    fn git(
        &self,
        thread_id: Option<i64>,
        dir: &std::path::Path,
        op: skyelab_protocol::GitOp,
    ) -> Result<skyelab_protocol::GitReply, RpcError> {
        let dir = dir.to_owned();
        let timeout = if op.reads() {
            REPLY_TIMEOUT
        } else {
            GIT_TIMEOUT
        };
        self.ask_within(timeout, |reply, gate| RemoteCall::Git {
            thread_id,
            dir,
            op,
            reply,
            gate,
        })
    }

    fn shelve_thread(
        &self,
        thread_id: i64,
        settled: bool,
        snoozed_until: Option<i64>,
    ) -> Result<(), RpcError> {
        self.ask(|reply, gate| RemoteCall::Shelve {
            thread_id,
            settled,
            snoozed_until,
            reply,
            gate,
        })
    }
}
