//! Client ↔ environment RPC: JSON messages, one per WebSocket text frame.
//!
//! The client sends [`Request`]s, each with an id. The environment answers each with a [`ServerMessage::Response`]
//! or [`ServerMessage::Error`] carrying the same id, and pushes [`ServerMessage::Event`]s on its own.
//! The first request on a connection must be [`Call::Hello`]; [`negotiate`] decides whether the versions match.

use serde::{Deserialize, Serialize};

mod delegate;
mod device;
mod folders;
mod git;
mod magicdns;
mod resources;
mod rows;
mod shell;
mod terminal;
mod turn;
pub use delegate::{DELEGATION_SINCE_MINOR, DelegateOp, DelegatedFrom, Delegator, Login};
pub use device::{device_code, device_key_hash, is_device_key, new_device_key};
pub use folders::{FolderEntry, FolderListing, MAX_BROWSE_PATH, MAX_FOLDERS, PROJECTS_SINCE_MINOR};
pub use git::{
    BranchInfo, BranchList, ChangedFile, DiffRow, DirEntry, DirListing, EntryKind, FileContent,
    FileStatus, GIT_MORE_SINCE_MINOR, GIT_SINCE_MINOR, GIT_WRITE_TIMEOUT, GitAt, GitOp, GitReply,
    LineKind, MAX_BRANCH_NAME, MAX_BRANCHES, MAX_COMMIT_PATHS, MAX_DIFF_BYTES, MAX_DIR_ENTRIES,
    MAX_GIT_PATH, MAX_GIT_TEXT, MAX_LISTED_FILES, WireChanges, bounded_paths, plain_path,
};
pub use magicdns::is_magicdns_name;
pub use resources::{
    AccountInfo, DaySpend, MAX_DAY_VALUE, MAX_RESOURCE_ITEMS, MAX_RESOURCE_TEXT, MachineResources,
    ModelOption, ProviderInfo, RESOURCES_SINCE_MINOR, SPEND_DAYS, UsageLimit,
};
pub use rows::{Project, Thread, ThreadRow};
pub use shell::{ShellChange, ShellDelta, ShellSnapshot};
pub use terminal::{
    MAX_TERMINAL_INPUT, MAX_TERMINALS_PER_DEVICE, ScriptRef, TERMINALS_SINCE_MINOR, TerminalEvent,
    terminal_data, terminal_input,
};
pub use turn::{
    MAX_WIRE_ATTACHMENT_BYTES, MAX_WIRE_ATTACHMENTS, TURN_OPTIONS_SINCE_MINOR, TurnOptions,
    WireAttachment,
};

/// Minor bumps only add optional fields, methods or error codes. A major bump breaks the wire format.
pub const VERSION: Version = Version {
    major: 1,
    minor: 15,
};

/// The minor version that added [`ThreadEvent::sent`]: a sent message's chips and file names.
pub const SENT_SINCE_MINOR: u32 = 15;

/// The minor version that added port forwarding (`forward_port`, `stop_forward`, `open_tunnel`).
pub const FORWARDS_SINCE_MINOR: u32 = 5;

/// The minor version that added `shelve_thread` and the thread's settled and snoozed state.
pub const SHELVES_SINCE_MINOR: u32 = 6;

/// The minor version that added the shell stream (`subscribe_shell`, [`ServerMessage::Shell`]) and the thread row's
/// sidebar fields.
pub const SHELL_SINCE_MINOR: u32 = 7;

/// The hello capability a tunnel connection declares (1.5): it may only call `open_tunnel`, gets no pushed events,
/// and isn't listed as a connected device.
pub const TUNNEL_CAPABILITY: &str = "tunnel";

/// The TCP port an environment's daemon listens on, and a client dials, unless configured otherwise.
pub const DEFAULT_PORT: u16 = 7287;

pub type RequestId = u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
}

/// The version this environment speaks to `client`, or [`ErrorCode::UnsupportedVersion`] for another major.
pub fn negotiate(client: Version) -> Result<Version, RpcError> {
    if client.major == VERSION.major {
        Ok(VERSION)
    } else {
        Err(RpcError::new(
            ErrorCode::UnsupportedVersion,
            format!(
                "protocol {}.x is not supported, this environment speaks {}.{}",
                client.major, VERSION.major, VERSION.minor
            ),
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    pub id: RequestId,
    #[serde(flatten)]
    pub call: Call,
}

impl Request {
    /// Parses one text frame. On failure, the error to send back, with the request's id when it had a readable one.
    pub fn parse(text: &str) -> Result<Self, ServerMessage> {
        serde_json::from_str(text).map_err(|e| {
            #[derive(Deserialize)]
            struct IdOnly {
                id: RequestId,
            }
            ServerMessage::Error {
                id: serde_json::from_str::<IdOnly>(text).ok().map(|r| r.id),
                error: RpcError::new(ErrorCode::BadRequest, e.to_string()),
            }
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "method", content = "params", rename_all = "snake_case")]
pub enum Call {
    /// A client sends nothing else until its reply: the serving machine then widens the socket's message cap, and
    /// bytes sent meanwhile are lost (1.10).
    Hello {
        protocol: Version,
        #[serde(default)]
        capabilities: Vec<String>,
        /// This client install's key (1.2). The serving machine admits only keys the user approved there, for the
        /// device they were approved on.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        device_key: Option<String>,
    },
    ListProjects,
    ListThreads {
        project_id: i64,
    },
    /// Events with `seq` greater than `seq`, oldest first, at most a page of them: ask again from the last
    /// seq until the reply is empty. `seq: 0` starts at the beginning.
    ThreadEventsSince {
        thread_id: i64,
        seq: i64,
    },
    StartThread {
        project_id: i64,
        prompt: String,
        /// The composer's model, effort, mode and attachments (1.10). Sent only to a 1.10 machine.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        options: Option<TurnOptions>,
    },
    SendMessage {
        thread_id: i64,
        text: String,
        /// As on `start_thread` (1.10).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        options: Option<TurnOptions>,
    },
    Interrupt {
        thread_id: i64,
    },
    /// Answers a permission request the thread's agent is waiting on (1.3): `request_id` is the `id` of the
    /// agent event `{"Permission": {"id", "tool", "input"}}`.
    AnswerPermission {
        thread_id: i64,
        request_id: String,
        decision: PermissionAnswer,
    },
    /// Answers an AskUserQuestion the thread's agent is waiting on (1.4): one list of picked labels (or typed text)
    /// per question, in the question order of the agent event `{"Permission": {"id", "tool": "AskUserQuestion"}}`.
    AnswerQuestions {
        thread_id: i64,
        request_id: String,
        answers: Vec<Vec<String>>,
    },
    /// Lets this connection's device tunnel to `port` on the serving machine's loopback (1.5), until it calls
    /// `stop_forward` or this connection ends. Answered with [`Reply::Forwarded`]. Refused for system, own and
    /// denylisted ports, and when nothing listens there.
    ForwardPort {
        port: u16,
    },
    /// Ends the forward `token` names and every tunnel opened through it (1.5).
    StopForward {
        port: u16,
        token: String,
    },
    /// Turns this connection, which declared [`TUNNEL_CAPABILITY`] in hello, into a tunnel to `port` on the serving
    /// machine's loopback (1.5). Allowed only while another live connection of the same approved device holds the
    /// forward `token` names. After the `Ok` reply the connection carries raw TCP bytes in binary frames both ways,
    /// and nothing else.
    OpenTunnel {
        port: u16,
        token: String,
    },
    /// Puts the thread on a shelf on the serving machine, whose store and sidebar change (1.6): settled, snoozed
    /// until `snoozed_until` (Unix ms), or neither (back in the list). Both at once is a bad request: a thread is on
    /// one shelf at a time. Setting the whole state, not a toggle, lets an undo put back exactly what was there.
    ShelveThread {
        thread_id: i64,
        settled: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        snoozed_until: Option<i64>,
    },
    /// Every listed project and thread now, answered with [`Reply::Shell`], then each change after it pushed on
    /// this connection as [`ServerMessage::Shell`] (1.7). Subscribing again replaces the stream with a new snapshot:
    /// that is how a client recovers from a gap or a reconnect.
    SubscribeShell,
    /// An agent on the calling machine delegates here (1.8). Answered with [`Reply::Delegated`].
    Delegate {
        caller: Delegator,
        op: DelegateOp,
    },
    /// This machine's providers, models, accounts and usage limits now, answered with [`Reply::Resources`], then the
    /// whole set again as [`ServerMessage::Resources`] each time it changes (1.9). Subscribing again sends it anew.
    SubscribeResources,
    /// The subfolders of a typed path on this machine (1.11), answered with [`Reply::Folders`]. Needs the device's
    /// browse scope there.
    BrowseFolder {
        path: String,
    },
    /// Adds a folder on this machine as a project bound to one of its accounts (1.11), answered with
    /// [`Reply::ProjectAdded`]. `account_id` is an [`AccountInfo::id`] from its resources; it may be left out only
    /// when the folder already runs on an account there. Needs the device's add-projects scope there.
    AddProject {
        path: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        account_id: Option<String>,
    },
    /// Opens a shell on this machine (1.13) in project `project_id`'s folder, or in thread `thread_id`'s worktree
    /// (a thread of that project), under the account that folder is bound to here. `script_id` types that project
    /// script into it, as the local Run does. `terminal_id` is the client's own name for it, unique on this
    /// connection: output and the exit come as [`ServerMessage::Terminal`] under it, and may arrive before the
    /// `Ok`. Needs the device's terminal scope there. Closing the connection ends every terminal it opened.
    TerminalOpen {
        terminal_id: u64,
        project_id: i64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        thread_id: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        script_id: Option<i64>,
        cols: u16,
        rows: u16,
    },
    /// Types `data` (standard base64, at most [`MAX_TERMINAL_INPUT`] bytes) into an open terminal (1.13).
    TerminalWrite {
        terminal_id: u64,
        data: String,
    },
    /// The terminal's new size in cells (1.13).
    TerminalResize {
        terminal_id: u64,
        cols: u16,
        rows: u16,
    },
    /// Ends the terminal's shell (1.13); its `exited` still comes.
    TerminalClose {
        terminal_id: u64,
    },
    /// Reads or acts on a thread's (or project's) folder here (1.12): [`Reply::Git`]. Reads need the device's browse
    /// and run-threads scopes; commit, push, pull and PRs need run threads.
    Git {
        at: GitAt,
        op: GitOp,
    },
}

/// What a remote user may answer a permission request with (1.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionAnswer {
    AllowOnce,
    /// Allow it and its like while the agent runs.
    AllowThread,
    Deny,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    Response {
        id: RequestId,
        result: Reply,
    },
    /// `id` is `None` only when the request was unreadable.
    Error {
        id: Option<RequestId>,
        error: RpcError,
    },
    /// A new event on a thread, pushed to every connection that said hello.
    Event(ThreadEvent),
    /// A change to the listed projects and threads (1.7), pushed only after this connection's `subscribe_shell`
    /// was answered, in seq order.
    Shell(ShellChange),
    /// This machine's resources after a change (1.9), pushed only after this connection's `subscribe_resources` was
    /// answered. The newest one replaces the last.
    Resources(MachineResources),
    /// Output or the end of a terminal this connection opened (1.13).
    Terminal(TerminalEvent),
}

impl ServerMessage {
    pub fn to_json(&self) -> String {
        // Plain structs, strings and integers: serializing can't fail.
        serde_json::to_string(self)
            .unwrap_or_else(|_| unreachable!("ServerMessage always serializes"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "data", rename_all = "snake_case")]
pub enum Reply {
    Hello(Hello),
    Projects(Vec<Project>),
    Threads(Vec<Thread>),
    Events(Vec<ThreadEvent>),
    ThreadStarted {
        thread_id: i64,
    },
    /// `forward_port` succeeded (1.5): tunnels and `stop_forward` name the forward by this token.
    Forwarded {
        token: String,
    },
    /// The answer to `subscribe_shell` (1.7).
    Shell(ShellSnapshot),
    /// A `delegate` call's answer (1.8): the same JSON the local tool would give.
    Delegated(serde_json::Value),
    /// The answer to `subscribe_resources` (1.9).
    Resources(MachineResources),
    /// The answer to `browse_folder` (1.11).
    Folders(FolderListing),
    /// The answer to `add_project` (1.11): the project as listed there.
    ProjectAdded(Box<Project>),
    /// The answer to `git` (1.12), boxed: a diff outweighs every other reply.
    Git(Box<GitReply>),
    /// For calls with nothing to return (`send_message`, `interrupt`, `answer_permission`, `answer_questions`,
    /// `stop_forward`, `open_tunnel`, `shelve_thread`).
    Ok,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    pub protocol: Version,
    pub capabilities: Vec<String>,
    /// The serving machine's Tailscale node StableID (1.1). A client pins it per name, so a name that moves to
    /// another node is noticed. `None` from a 1.0 server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RpcError {
    pub code: ErrorCode,
    pub message: String,
}

impl RpcError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    UnsupportedVersion,
    HelloRequired,
    BadRequest,
    NotFound,
    TooManyRequests,
    /// The method exists but this environment can't run it yet.
    NotWired,
    Internal,
    /// Hello from a device key the user hasn't approved on that machine (1.2). The connection closes; the user
    /// is asked there.
    NotApproved,
    /// Hello from a device key the user turned down on that machine (1.2). The connection closes.
    Denied,
    /// A `delegate` call this machine doesn't allow (1.8): no link, a login that doesn't match, another provider.
    DelegationNotAllowed,
    /// The device is approved but not allowed this there (1.11): a scope that is off (the message names it, to turn
    /// on in Settings → Sharing & access on that machine), or a folder outside what other devices may reach there.
    NotPermitted,
    /// A code from a newer minor version.
    #[serde(other)]
    Unknown,
}

/// How much of a thread's last reply [`Thread::preview`] carries: enough for a sidebar row's two lines.
pub const PREVIEW_CHARS: usize = 400;

/// A tool result's image block as one line: "Image (205 KB)", plus " not kept" once the serving machine's store
/// dropped its bytes (it leaves `omitted_bytes` in their place). Shared by every client's timeline.
pub fn image_label(block: &serde_json::Value) -> String {
    let source = &block["source"];
    let omitted = source["omitted_bytes"]
        .as_u64()
        .or(block["omitted_bytes"].as_u64());
    let data = source["data"].as_str().or(block["data"].as_str());
    // Base64 is 4 characters per 3 bytes.
    let Some(bytes) = omitted.or(data.map(|d| d.len() as u64 / 4 * 3)) else {
        return "Image".to_owned();
    };
    let size = match bytes {
        b if b >= 1024 * 1024 => format!("{:.1} MB", b as f64 / (1024.0 * 1024.0)),
        b => format!("{} KB", ((b + 512) / 1024).max(1)),
    };
    let kept = if omitted.is_some() { " not kept" } else { "" };
    format!("Image ({size}){kept}")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreadEvent {
    pub thread_id: i64,
    /// 1, 2, 3… per thread. A gap means missed pushes: fetch them with `thread_events_since`.
    pub seq: i64,
    pub kind: String,
    /// The agent layer's JSON, passed through as text.
    pub payload_json: String,
    pub created_at: i64,
    /// A prompt or steer row's chips and file names, as the sending app keeps them (its JSON, passed through), when
    /// it kept any (1.15). Filled by `thread_events_since` only: a pushed row goes out before they are stored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sent: Option<String>,
    /// Set by the client, never sent: the server pushed this event as it was stored, so it can't carry `sent` yet.
    /// A fetched one (a replay, a fill) carries whatever was kept by then.
    #[serde(skip)]
    pub pushed: bool,
}
