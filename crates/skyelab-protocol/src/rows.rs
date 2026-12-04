//! The project and thread rows a machine lists (1.0–1.13): what a client's sidebar draws.

use serde::{Deserialize, Serialize};

use crate::{DelegatedFrom, ScriptRef};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    pub id: i64,
    pub name: String,
    pub path: String,
    /// Unix ms (1.7). 0 from an older server.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub created_at: i64,
    /// The provider kind (`claude`, `codex`, …) the folder is bound to there (1.10): the composer lists that
    /// provider's models. `None` from an older server, or when the folder is unbound.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    /// The project's scripts there (1.13), to run in a terminal on that machine. Empty from an older server.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scripts: Vec<ScriptRef>,
    /// The account the folder is bound to there (1.14), as thread rows name it (an id holding an `@` goes out keyed),
    /// so a new thread's composer shows it before anything runs. `None` from an older server, or when unbound.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_id: Option<String>,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Thread {
    pub id: i64,
    pub project_id: i64,
    pub title: String,
    /// The account the thread runs under.
    pub account_id: String,
    /// That account's label in the serving machine's accounts.toml (1.1). `None` from a 1.0 server, or when the
    /// account isn't there any more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_label: Option<String>,
    pub status: String,
    /// Pinned on the serving machine (1.4): listed first.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
    /// The agent's last reply as stored (markdown), cut to [`PREVIEW_CHARS`] (1.4). `None` before any reply, or
    /// from an older server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<String>,
    /// When it was settled on the serving machine (Unix ms, 1.6). `None` when it isn't, or from an older server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settled_at: Option<i64>,
    /// Snoozed until then (Unix ms, 1.6): hidden while ahead, woke once passed. `None` from an older server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snoozed_until: Option<i64>,
    /// Unix milliseconds.
    pub created_at: i64,
    pub updated_at: i64,
    /// The rest of the serving machine's row (1.7), so a client's sidebar draws what that machine's own does.
    /// Empty or absent from an older server. Paths are the serving machine's.
    #[serde(default, flatten)]
    pub row: ThreadRow,
}

/// A thread row's fields beyond the 1.0–1.6 ones (1.7). Each is left out of the JSON when empty.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreadRow {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cwd: String,
    /// Which tool calls its agent may make without asking; the agent layer defines the values.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub permission_mode: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree_branch: Option<String>,
    /// The branch the thread last worked on in its folder; absent from an older server (an optional field: no bump).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree_base: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pr_url: Option<String>,
    /// `open`, `draft`, `merged` or `closed`, as last read there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pr_state: Option<String>,
    /// The thread whose agent delegated this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_thread_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pinned_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archived_at: Option<i64>,
    /// A turn finished there while nobody looked at it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unread: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forked_from: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side_of: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compare_group: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheduled_task_id: Option<i64>,
    /// Usage limited: it continues by itself then (Unix ms).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit_resume_at: Option<i64>,
    /// Imported as history only (another account's, or with nothing left to continue): never continued. Says where it
    /// ran.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history_only: Option<String>,
    /// Started by an agent on another machine (1.8).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delegated_from: Option<DelegatedFrom>,
}
