//! Opt-in product analytics (docs/decisions/platform.md, "Analytics"): the closed set of events SkyeLab may send, the
//! allowlists that bound their names, keys and values, and the PostHog `/batch/` body. No GPUI, no network: the app
//! owns the consent gate and the sender.
//!
//! Values are bools, numbers, `&'static str` from fixed lists, or a [`Code`] (`[a-z0-9_:-]`, crash data only), so a
//! path, a name, a title or a prompt has no way in.

use crate::Provider;
use serde_json::{Map, Value as Json, json};

mod spool;
pub use spool::{SPOOL, crash_event, install_id, take_spool, write_spool};

/// Every event name SkyeLab can send.
pub const EVENTS: &[&str] = &[
    "app_launched",
    "account_added",
    "folder_bound",
    "thread_started",
    "turn_completed",
    "turn_failed",
    "permission_asked",
    "permission_answered",
    "page_opened",
    "git_commit",
    "git_push",
    "pr_opened",
    "pr_merged",
    "generation_completed",
    "crash",
];

/// Every property key an event may carry (the common ones included).
pub const KEYS: &[&str] = &[
    "version",
    "os",
    "arch",
    "channel",
    "first_launch",
    "provider",
    "mode",
    "model_family",
    "duration_ms",
    "ttft_ms",
    "tokens_in",
    "tokens_out",
    "cost_usd",
    "first_in_install",
    "failure",
    "tool",
    "allowed",
    "page",
    "section",
    "to",
    "ok",
    "kind",
    "crate",
    "module",
    "line",
    "thread",
];

const PROVIDERS: &[&str] = &["claude", "codex", "cursor", "antigravity"];
const MODES: &[&str] = &["default", "plan", "accept_edits", "bypass", "other"];
const MODEL_FAMILIES: &[&str] = &["opus", "sonnet", "haiku", "fable", "gpt", "gemini", "other"];
const TOOLS: &[&str] = &[
    "bash", "edit", "read", "web", "mcp", "question", "plan", "other",
];
const PAGES: &[&str] = &[
    "browser",
    "terminal",
    "devices",
    "changes",
    "pull_requests",
    "issues",
    "palette",
    "handoff",
    "t3_import",
    "settings",
];
/// The Settings sections' keys (`settings::Section::key` in the app).
pub const SETTINGS_SECTIONS: &[&str] = &[
    "general",
    "appearance",
    "chat",
    "diffs",
    "keys",
    "accounts",
    "scheduled",
    "usage",
    "projects",
    "source-control",
    "worktrees",
    "machines",
    "sharing",
    "connected-apps",
    "privacy",
    "about",
];
const GENERATIONS: &[&str] = &["title", "commit_message", "pr_description"];
const OSES: &[&str] = &["macos", "windows", "linux", "ios", "android", "other"];
const ARCHES: &[&str] = &["aarch64", "x86_64", "other"];
const CHANNELS: &[&str] = &["dev", "nightly", "stable"];
/// Our own crates, the only ones a crash location may name.
pub const CRATES: &[&str] = &[
    "skyelab-agent",
    "skyelab-app",
    "skyelab-browser",
    "skyelab-client",
    "skyelab-core",
    "skyelab-daemon",
    "skyelab-devices",
    "skyelab-env",
    "skyelab-git",
    "skyelab-protocol",
    "skyelab-store",
    "skyelab-tailnet",
    "skyelab-terminal",
    "skyelab-ui",
    "other",
];

/// The fixed strings `key` may hold; empty for keys that hold no string.
pub fn allowed_values(key: &str) -> &'static [&'static str] {
    match key {
        "version" => &[VERSION],
        "os" => OSES,
        "arch" => ARCHES,
        "channel" => CHANNELS,
        "provider" | "to" => PROVIDERS,
        "mode" => MODES,
        "model_family" => MODEL_FAMILIES,
        "failure" => {
            // Turn and git failures share the key; each event draws from its own list.
            const ALL: &[&str] = &[
                "login",
                "limit",
                "crash",
                "missing_session",
                "interrupted",
                "auth",
                "rejected",
                "hook",
                "network",
                "other",
            ];
            ALL
        }
        "tool" => TOOLS,
        "page" => PAGES,
        "section" => SETTINGS_SECTIONS,
        "kind" => GENERATIONS,
        "crate" => CRATES,
        _ => &[],
    }
}

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// A property value.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Bool(bool),
    Num(f64),
    Str(&'static str),
    Code(Code),
}

/// The one owned string an event may carry: lowercase ASCII letters, digits, `_`, `:` and `-`, 1 to 64 of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Code(String);

impl Code {
    pub fn new(s: &str) -> Option<Self> {
        let ok = (1..=64).contains(&s.len())
            && s.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_:-".contains(c));
        ok.then(|| Self(s.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Why a turn failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    Login,
    Limit,
    Crash,
    MissingSession,
    Interrupted,
    Other,
}

/// A git or GitHub action from the Changes tab or the PR actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitAction {
    Commit,
    Push,
    PrOpened,
    PrMerged,
}

/// A one-shot generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Generation {
    Title,
    CommitMessage,
    PrDescription,
}

/// A page, pane or dialog the user opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Browser,
    Terminal,
    Devices,
    Changes,
    PullRequests,
    Issues,
    Palette,
    /// Continue in another provider.
    Handoff(Provider),
    T3Import,
    /// A Settings section, by its key.
    Settings(&'static str),
}

/// A finished turn.
#[derive(Debug, Clone, PartialEq)]
pub struct Turn {
    pub provider: Provider,
    pub model_family: &'static str,
    pub duration_ms: u64,
    pub ttft_ms: Option<u64>,
    pub tokens_in: Option<u64>,
    pub tokens_out: Option<u64>,
    pub cost_usd: Option<f64>,
    pub first_in_install: bool,
}

/// Where a panic happened: our crate and module, or `other`.
#[derive(Debug, Clone, PartialEq)]
pub struct Crash {
    pub krate: &'static str,
    pub module: Option<Code>,
    pub line: u32,
    pub thread: Code,
}

/// Everything SkyeLab can send.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    AppLaunched {
        first_launch: bool,
    },
    AccountAdded {
        provider: Provider,
    },
    FolderBound,
    ThreadStarted {
        provider: Provider,
        mode: &'static str,
    },
    TurnCompleted(Turn),
    TurnFailed {
        provider: Provider,
        failure: Failure,
        duration_ms: u64,
    },
    PermissionAsked {
        provider: Provider,
        tool: &'static str,
    },
    PermissionAnswered {
        tool: &'static str,
        allowed: bool,
    },
    PageOpened(Page),
    Git {
        action: GitAction,
        failure: Option<&'static str>,
    },
    Generated {
        kind: Generation,
        ok: bool,
        duration_ms: u64,
    },
    Crash(Crash),
}

fn provider(p: Provider) -> Value {
    Value::Str(match p {
        Provider::Claude => "claude",
        Provider::Codex => "codex",
        Provider::Cursor => "cursor",
        Provider::Antigravity => "antigravity",
    })
}

fn num(n: u64) -> Value {
    Value::Num(n as f64)
}

impl Event {
    pub fn name(&self) -> &'static str {
        match self {
            Event::AppLaunched { .. } => "app_launched",
            Event::AccountAdded { .. } => "account_added",
            Event::FolderBound => "folder_bound",
            Event::ThreadStarted { .. } => "thread_started",
            Event::TurnCompleted(_) => "turn_completed",
            Event::TurnFailed { .. } => "turn_failed",
            Event::PermissionAsked { .. } => "permission_asked",
            Event::PermissionAnswered { .. } => "permission_answered",
            Event::PageOpened(_) => "page_opened",
            Event::Git { action, .. } => match action {
                GitAction::Commit => "git_commit",
                GitAction::Push => "git_push",
                GitAction::PrOpened => "pr_opened",
                GitAction::PrMerged => "pr_merged",
            },
            Event::Generated { .. } => "generation_completed",
            Event::Crash(_) => "crash",
        }
    }

    /// The event's own properties. A string outside its key's list reads as `other`, so a caller passing a stray
    /// literal still can't send it.
    pub fn props(&self) -> Vec<(&'static str, Value)> {
        let mut p: Vec<(&'static str, Value)> = match self {
            Event::AppLaunched { first_launch } => {
                vec![("first_launch", Value::Bool(*first_launch))]
            }
            Event::AccountAdded { provider: p } => vec![("provider", provider(*p))],
            Event::FolderBound => vec![],
            Event::ThreadStarted { provider: p, mode } => {
                vec![("provider", provider(*p)), ("mode", Value::Str(mode))]
            }
            Event::TurnCompleted(t) => {
                let mut v = vec![
                    ("provider", provider(t.provider)),
                    ("model_family", Value::Str(t.model_family)),
                    ("duration_ms", num(t.duration_ms)),
                    ("first_in_install", Value::Bool(t.first_in_install)),
                ];
                v.extend(t.ttft_ms.map(|n| ("ttft_ms", num(n))));
                v.extend(t.tokens_in.map(|n| ("tokens_in", num(n))));
                v.extend(t.tokens_out.map(|n| ("tokens_out", num(n))));
                v.extend(t.cost_usd.map(|c| ("cost_usd", Value::Num(c))));
                v
            }
            Event::TurnFailed {
                provider: p,
                failure,
                duration_ms,
            } => vec![
                ("provider", provider(*p)),
                ("failure", Value::Str(failure_str(*failure))),
                ("duration_ms", num(*duration_ms)),
            ],
            Event::PermissionAsked { provider: p, tool } => {
                vec![("provider", provider(*p)), ("tool", Value::Str(tool))]
            }
            Event::PermissionAnswered { tool, allowed } => {
                vec![
                    ("tool", Value::Str(tool)),
                    ("allowed", Value::Bool(*allowed)),
                ]
            }
            Event::PageOpened(page) => page_props(*page),
            Event::Git { failure, .. } => {
                let mut v = vec![("ok", Value::Bool(failure.is_none()))];
                v.extend(failure.map(|f| ("failure", Value::Str(f))));
                v
            }
            Event::Generated {
                kind,
                ok,
                duration_ms,
            } => vec![
                (
                    "kind",
                    Value::Str(match kind {
                        Generation::Title => "title",
                        Generation::CommitMessage => "commit_message",
                        Generation::PrDescription => "pr_description",
                    }),
                ),
                ("ok", Value::Bool(*ok)),
                ("duration_ms", num(*duration_ms)),
            ],
            Event::Crash(c) => {
                let mut v = vec![("crate", Value::Str(c.krate))];
                v.extend(c.module.clone().map(|m| ("module", Value::Code(m))));
                v.push(("line", num(u64::from(c.line))));
                v.push(("thread", Value::Code(c.thread.clone())));
                v
            }
        };
        for (key, value) in &mut p {
            if let Value::Str(s) = value
                && !allowed_values(key).contains(s)
            {
                *s = "other";
            }
        }
        p
    }

    /// One sample of every variant, for the allowlist tests here and in the app.
    pub fn every() -> Vec<Event> {
        let turn = Turn {
            provider: Provider::Claude,
            model_family: "opus",
            duration_ms: 1200,
            ttft_ms: Some(300),
            tokens_in: Some(10),
            tokens_out: Some(20),
            cost_usd: Some(0.0125),
            first_in_install: true,
        };
        vec![
            Event::AppLaunched { first_launch: true },
            Event::AccountAdded {
                provider: Provider::Codex,
            },
            Event::FolderBound,
            Event::ThreadStarted {
                provider: Provider::Claude,
                mode: "plan",
            },
            Event::TurnCompleted(turn),
            Event::TurnFailed {
                provider: Provider::Cursor,
                failure: Failure::Login,
                duration_ms: 5,
            },
            Event::PermissionAsked {
                provider: Provider::Claude,
                tool: "bash",
            },
            Event::PermissionAnswered {
                tool: "edit",
                allowed: false,
            },
            Event::PageOpened(Page::Settings("privacy")),
            Event::PageOpened(Page::Handoff(Provider::Codex)),
            Event::Git {
                action: GitAction::Commit,
                failure: None,
            },
            Event::Git {
                action: GitAction::Push,
                failure: Some("auth"),
            },
            Event::Git {
                action: GitAction::PrOpened,
                failure: None,
            },
            Event::Git {
                action: GitAction::PrMerged,
                failure: Some("other"),
            },
            Event::Generated {
                kind: Generation::Title,
                ok: true,
                duration_ms: 900,
            },
            crash_event(
                "crates/skyelab-app/src/workspace/composer.rs",
                42,
                Some("main"),
            ),
        ]
    }
}

fn failure_str(f: Failure) -> &'static str {
    match f {
        Failure::Login => "login",
        Failure::Limit => "limit",
        Failure::Crash => "crash",
        Failure::MissingSession => "missing_session",
        Failure::Interrupted => "interrupted",
        Failure::Other => "other",
    }
}

fn page_props(page: Page) -> Vec<(&'static str, Value)> {
    let name = match page {
        Page::Browser => "browser",
        Page::Terminal => "terminal",
        Page::Devices => "devices",
        Page::Changes => "changes",
        Page::PullRequests => "pull_requests",
        Page::Issues => "issues",
        Page::Palette => "palette",
        Page::Handoff(_) => "handoff",
        Page::T3Import => "t3_import",
        Page::Settings(_) => "settings",
    };
    let mut v = vec![("page", Value::Str(name))];
    match page {
        Page::Handoff(p) => v.push(("to", provider(p))),
        Page::Settings(key) => v.push(("section", Value::Str(key))),
        _ => {}
    }
    v
}

/// The build's channel: `dev` for a debug build, `nightly` for a pre-release version, else `stable`.
pub fn channel() -> &'static str {
    if cfg!(debug_assertions) {
        "dev"
    } else if VERSION.contains('-') {
        "nightly"
    } else {
        "stable"
    }
}

fn os() -> &'static str {
    let os = std::env::consts::OS;
    OSES.iter().find(|o| **o == os).copied().unwrap_or("other")
}

fn arch() -> &'static str {
    let arch = std::env::consts::ARCH;
    ARCHES
        .iter()
        .find(|a| **a == arch)
        .copied()
        .unwrap_or("other")
}

/// A model name as its family; anything not on the list is `other`.
pub fn model_family(model: &str) -> &'static str {
    let m = model.to_ascii_lowercase();
    let has = |s| m.contains(s);
    if has("/") || has("\\") {
        "other"
    } else if has("opus") {
        "opus"
    } else if has("sonnet") {
        "sonnet"
    } else if has("haiku") {
        "haiku"
    } else if has("fable") {
        "fable"
    } else if has("gpt") || has("codex") {
        "gpt"
    } else if has("gemini") {
        "gemini"
    } else {
        "other"
    }
}

/// A tool name (Claude's, Codex's) as its kind.
pub fn tool_kind(tool: &str) -> &'static str {
    match tool {
        _ if tool.starts_with("mcp__") => "mcp",
        "Bash" | "BashOutput" | "commandExecution" | "shell" | "exec_command" => "bash",
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" | "fileChange" | "apply_patch" => "edit",
        "Read" | "Glob" | "Grep" | "LS" => "read",
        "WebFetch" | "WebSearch" => "web",
        "AskUserQuestion" => "question",
        "ExitPlanMode" => "plan",
        _ => "other",
    }
}

/// A permission mode (`skyelab_agent::Mode::as_str`) as a fixed value.
pub fn mode(mode: &str) -> &'static str {
    match mode {
        "default" => "default",
        "plan" => "plan",
        "acceptEdits" | "accept-edits" | "accept_edits" => "accept_edits",
        "bypassPermissions" | "bypass" => "bypass",
        _ => "other",
    }
}

/// A git or gh error message as a failure kind.
pub fn git_failure(error: &str) -> &'static str {
    let e = error.to_ascii_lowercase();
    let any = |words: &[&str]| words.iter().any(|w| e.contains(w));
    if any(&[
        "permission denied",
        "403",
        "401",
        "authentication",
        "could not read username",
        "not logged",
    ]) {
        "auth"
    } else if any(&["rejected", "non-fast-forward", "fetch first"]) {
        "rejected"
    } else if any(&["hook"]) {
        "hook"
    } else if any(&[
        "could not resolve host",
        "timed out",
        "connection",
        "network",
    ]) {
        "network"
    } else {
        "other"
    }
}

/// The accounts added and folders bound (a binding to a folder that had none) by an edit of accounts.toml.
pub fn account_changes(
    before: &crate::AccountsConfig,
    after: &crate::AccountsConfig,
) -> Vec<Event> {
    let added = after
        .accounts
        .iter()
        .filter(|a| !before.accounts.iter().any(|b| b.id == a.id))
        .map(|a| Event::AccountAdded {
            provider: a.provider,
        });
    let bound = after
        .bindings
        .iter()
        .filter(|a| !before.bindings.iter().any(|b| b.path == a.path))
        .map(|_| Event::FolderBound);
    added.chain(bound).collect()
}

/// An event with the time it happened.
#[derive(Debug, Clone, PartialEq)]
pub struct Stamped {
    pub event: Event,
    /// RFC 3339, UTC.
    pub at: String,
}

impl Stamped {
    pub fn now(event: Event) -> Self {
        Self {
            event,
            at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
        }
    }
}

/// One event as PostHog's capture JSON: `{event, timestamp, properties}`, the common properties included.
pub fn event_json(install_id: &str, e: &Stamped) -> Json {
    let mut props = Map::new();
    props.insert("distinct_id".into(), json!(install_id));
    props.insert("$process_person_profile".into(), json!(false));
    props.insert("$geoip_disable".into(), json!(true));
    props.insert("$lib".into(), json!("skyelab"));
    let common = [
        ("version", Value::Str(VERSION)),
        ("os", Value::Str(os())),
        ("arch", Value::Str(arch())),
        ("channel", Value::Str(channel())),
    ];
    for (k, v) in common.into_iter().chain(e.event.props()) {
        let v = match v {
            Value::Bool(b) => json!(b),
            Value::Num(n) => json!(n),
            Value::Str(s) => json!(s),
            Value::Code(c) => json!(c.0),
        };
        props.insert(k.into(), v);
    }
    json!({"event": e.event.name(), "timestamp": e.at, "properties": props})
}

/// The body of one POST to PostHog's `/batch/`.
pub fn batch_body(token: &str, install_id: &str, events: &[Stamped]) -> Vec<u8> {
    let batch: Vec<Json> = events.iter().map(|e| event_json(install_id, e)).collect();
    json!({"api_key": token, "batch": batch})
        .to_string()
        .into_bytes()
}
