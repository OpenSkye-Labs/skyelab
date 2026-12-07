//! What a thread's tab tells the workspace.

use skyelab_store::Thread;
use std::path::PathBuf;

pub enum ThreadViewEvent {
    /// The thread got its store row (the first prompt was sent).
    Started(Box<Thread>),
    /// A thread on another machine started there (its first message was taken): its machine's list is stale.
    RemoteStarted,
    /// The agent's Result event arrived: its changes may be on disk now.
    TurnDone,
    /// The thread got a generated title (already stored).
    Retitled(String),
    /// The limit banner scheduled (`Some`, ms since the epoch, stored) or cancelled the thread's resume at the reset.
    LimitResume(Option<i64>),
    /// The agent reported its account's usage limits (stored): the details card reads them again.
    UsageReported,
    OpenChanges,
    /// The composer footer's Open Changes button: as `OpenChanges`, with the keys moved into the panel (#235). The
    /// action, run while typing, leaves them in the prompt.
    OpenChangesFocused,
    /// The details card's Commit & push menu: run it in this thread's Changes tab.
    Git(GitAction),
    /// A file the agent's work names (a card's path, a link): show it in the Changes tab.
    OpenPath(PathBuf),
    /// A reply links to a file (relative to the thread's folder, or absolute): show it in the Preview tab at the line.
    Preview(PathBuf, Option<u32>),
    /// A subagent card was clicked: its timeline opens in a right-panel tab.
    OpenSubagent(String),
    /// A file a turn changed: the Changes tab scoped to that checkpoint turn, at the file.
    OpenTurnPath(u32, PathBuf),
    /// The folder's files or checkpoints changed (a turn's checkpoint, a branch switch): Changes tabs reload.
    FilesChanged,
    /// Run a project script in this thread's folder, on its account.
    RunScript(Box<skyelab_store::ProjectScript>),
    /// The details card unlinked this pull request from the thread: the workspace offers to undo it.
    PrUnlinked(String),
    /// The thread's pull request link changed (opened, unlinked, linked again): its Changes tabs redraw their header.
    PrLinked,
    /// The PR actions dialog merged or reviewed the thread's pull request: read it again now.
    PrActed,
    /// The project's scripts were edited.
    ScriptsChanged,
    /// Open a side chat of this thread: a new one (with its first question), or a stored one by id.
    Side(crate::workspace::side_chat::SideAsk),
    /// Send the draft to each of its ticked models, under this account (`compare.rs`).
    Compare(Box<skyelab_core::Account>),
    /// The thread got a new worktree: the project's setup scripts run there.
    WorktreeCreated {
        cwd: PathBuf,
        account_id: String,
    },
    /// Sign in to this MCP server (a needs-auth row's Sign in): its login runs in a terminal, under the thread's account.
    McpSignIn(String),
    /// A terminal in the thread's worktree, under the thread's account.
    OpenTerminal {
        cwd: PathBuf,
        account_id: String,
    },
}

/// What the details card's Commit & push menu runs (T3's GitActionsControl).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitAction {
    Commit,
    CommitPush,
    Push,
    /// Fast-forward only.
    Pull,
    OpenPr,
}
