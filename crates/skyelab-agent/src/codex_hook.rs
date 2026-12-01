//! Codex's PreToolUse hook (#131). Codex runs commands it deems safe without asking SkyeLab, and its hooks can only
//! deny, never ask (an "ask" answer fails and lets the call run). So for a call whose input holds a hidden bidi,
//! zero-width or tag character, outside Full access (quiet there, as Claude's hook), SkyeLab's hook asks the user itself: it connects to the
//! session's private socket, SkyeLab shows the approval card, and the hook stays silent on Allow once or denies.
//!
//! The hook is SkyeLab's own executable run as `<exe> --codex-pre-tool-hook <socket> <token>`. A call without a
//! hidden character opens no connection. Everything that isn't an explicit allow denies: input it can't read, no
//! socket, no acknowledgement within [`ACK`], a closed connection, any reply but `allow`, and its own deadline,
//! which ends before Codex's `timeoutSec` (a Codex timeout would let the call run).
//!
//! The listener ([`Server`]) takes a connection only with the launch's random token and only from a process inside
//! that thread's own Codex process tree. A caller can only raise a card; the answer goes back on its connection.

use crate::Event;
use crate::pre_tool_hook::{MAX_INPUT, exe_word, hidden_in};
use serde_json::{Value, json};
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The argument that runs the Codex hook instead of the app.
pub const CODEX_HOOK_FLAG: &str = "--codex-pre-tool-hook";
/// The `timeoutSec` SkyeLab gives Codex for the hook.
pub const TIMEOUT_SECS: u64 = 3600;
/// How long before Codex's timeout the hook gives up and denies.
const MARGIN_SECS: u64 = 60;
/// How long SkyeLab has to acknowledge an ask (the user's answer can take up to [`deadline`]).
const ACK: Duration = Duration::from_secs(5);
/// The most hook input sent to SkyeLab; a bigger call is denied without a card.
pub(crate) const MAX_ASK: usize = 1 << 20;
/// Most hook asks one Codex process may have open; more are denied.
pub(crate) const MAX_OPEN: usize = 16;

/// How long the hook waits for the user's answer: Codex's timeout less the margin. Debug builds take
/// `SKYELAB_HOOK_DEADLINE_MS` instead, so tests run the same wait in milliseconds.
pub fn deadline() -> Duration {
    #[cfg(debug_assertions)]
    if let Some(ms) = std::env::var("SKYELAB_HOOK_DEADLINE_MS")
        .ok()
        .and_then(|v| v.parse().ok())
    {
        return Duration::from_millis(ms);
    }
    Duration::from_secs(TIMEOUT_SECS - MARGIN_SECS)
}

/// Codex's answer that blocks the call, with `why` shown to the model.
fn deny(why: &str) -> String {
    json!({
        "hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "deny",
            "permissionDecisionReason": why,
        }
    })
    .to_string()
}

const UNREADABLE: &str = "SkyeLab couldn't read this tool call, so it blocked it.";
const DENIED: &str = "SkyeLab blocked this call: its input holds hidden characters (bidi or zero-width) that can \
    make it read as something else, and the user didn't allow it.";

/// The hook's answer to Codex's PreToolUse `input`: `Some(json)` denies, `None` lets Codex go on. `ask` is called only
/// for a call holding a hidden character, with the event, and says whether the user allowed it.
pub fn answer(input: &[u8], ask: impl FnOnce(&Value) -> bool) -> Option<String> {
    let Ok(v) = serde_json::from_slice::<Value>(input) else {
        return Some(deny(UNREADABLE));
    };
    if !v.is_object() {
        return Some(deny(UNREADABLE));
    }
    // Full access: nothing asks, by the user's choice, as Claude's hook (#129). Any other or missing mode is checked.
    if v["permission_mode"] == "bypassPermissions" {
        return None;
    }
    match hidden_in(&v) {
        None => Some(deny(UNREADABLE)),
        Some(false) => None,
        Some(true) if ask(&v) => None,
        Some(true) => Some(deny(DENIED)),
    }
}

/// Runs the hook: `args` follow the flag (`<socket> <token>`). Always exits 0: Codex reads the deny from stdout,
/// and any other failure would let the call run. A watchdog denies at [`deadline`] whatever the socket does.
pub fn main(args: &[String]) -> i32 {
    let wait = deadline();
    let watchdog = std::thread::Builder::new().spawn(move || {
        std::thread::sleep(wait);
        reply(Some(deny(DENIED)));
        std::process::exit(0);
    });
    if watchdog.is_err() {
        reply(Some(deny(DENIED))); // no deadline we can keep: never wait
        return 0;
    }
    // A panic would exit 101, a failure Codex runs the call after.
    let answered = std::panic::catch_unwind(|| {
        let mut input = Vec::new();
        let read = std::io::stdin()
            .lock()
            .take(MAX_INPUT + 1)
            .read_to_end(&mut input);
        match (read, args) {
            (Ok(n), [socket, token]) if n as u64 <= MAX_INPUT => {
                answer(&input, |v| ask(Path::new(socket), token, v, wait))
            }
            _ => Some(deny(UNREADABLE)),
        }
    });
    reply(answered.unwrap_or_else(|_| Some(deny(DENIED))));
    0
}

/// Writes the hook's one answer: the first call wins, so the watchdog and the main thread never both write.
fn reply(reply: Option<String>) {
    static WRITTEN: std::sync::Mutex<bool> = std::sync::Mutex::new(false);
    let mut written = WRITTEN.lock().unwrap_or_else(|e| e.into_inner());
    if std::mem::replace(&mut *written, true) {
        return;
    }
    if let Some(reply) = reply {
        let mut out = std::io::stdout().lock();
        let _ = out.write_all(reply.as_bytes()).and_then(|()| out.flush());
    }
}

/// Asks SkyeLab over `socket`: true only when it answers exactly `allow` within `wait`.
pub fn ask(socket: &Path, token: &str, v: &Value, wait: Duration) -> bool {
    let payload = json!({ "tool_name": v["tool_name"], "tool_input": v["tool_input"] }).to_string();
    if payload.len() > MAX_ASK {
        return false;
    }
    let start = Instant::now();
    let Ok(conn) = connect(socket) else {
        return false;
    };
    let reply = (|| -> std::io::Result<bool> {
        let mut w = conn.try_clone()?;
        w.write_all(format!("{token}\n{payload}\n").as_bytes())?;
        w.flush()?;
        let mut r = BufReader::new(conn);
        let line = |r: &mut BufReader<Conn>, until: Duration| -> std::io::Result<String> {
            let left = until.saturating_sub(start.elapsed());
            if left.is_zero() {
                return Err(std::io::ErrorKind::TimedOut.into());
            }
            // macOS refuses this (EINVAL) once the peer closed; the read below then returns at once.
            let _ = r.get_ref().set_read_timeout(Some(left));
            let mut s = String::new();
            (&mut *r).take(16).read_line(&mut s)?;
            Ok(s)
        };
        if line(&mut r, ACK.min(wait))? != "ack\n" {
            return Ok(false);
        }
        Ok(line(&mut r, wait)? == "allow\n")
    })();
    reply.unwrap_or(false)
}

#[cfg(unix)]
type Conn = std::os::unix::net::UnixStream;

/// Connects only to a socket in a dir of ours that nobody else can open: a dir swapped in by another user (the
/// `/tmp` fallback) can't answer for SkyeLab.
#[cfg(unix)]
fn connect(socket: &Path) -> std::io::Result<Conn> {
    use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
    let dir = std::fs::symlink_metadata(socket.parent().unwrap_or(Path::new("/")))?;
    if !dir.is_dir()
        || dir.permissions().mode() & 0o777 != 0o700
        || dir.uid() != rustix::process::getuid().as_raw()
    {
        return Err(std::io::ErrorKind::PermissionDenied.into());
    }
    Conn::connect(socket)
}

#[cfg(not(unix))]
type Conn = std::net::TcpStream;

/// Windows: no listener yet, so every hidden call is denied.
#[cfg(not(unix))]
fn connect(_socket: &Path) -> std::io::Result<Conn> {
    Err(std::io::ErrorKind::Unsupported.into())
}

/// The `-c` arguments that install the hook in `codex app-server`: the hook (every tool, [`TIMEOUT_SECS`]) and hooks
/// turned on, so the account's own config can't turn them off. `None` when `exe` can't be one shell word.
pub(crate) fn config_args(exe: &Path, socket: &str, token: &str) -> Option<[String; 4]> {
    let command = command(exe, socket, token)?;
    let command = serde_json::to_string(&command).ok()?; // a JSON string is a TOML basic string
    Some([
        "-c".into(),
        format!(
            "hooks={{PreToolUse=[{{matcher=\"*\",hooks=[{{type=\"command\",command={command},timeout={TIMEOUT_SECS}}}]}}]}}"
        ),
        "-c".into(),
        "features.hooks=true".into(),
    ])
}

/// The hook's command line, as Codex lists it in `hooks/list`.
pub(crate) fn command(exe: &Path, socket: &str, token: &str) -> Option<String> {
    let windows = cfg!(windows);
    let exe = exe_word(exe.to_str()?, windows)?;
    // Which shell Codex runs hooks with on Windows is unchecked: a quoted path that one can't start would be a hook
    // failure, which runs the call. Only a path that needs no quotes is used there; else the launch is refused.
    if windows && exe.starts_with('\'') {
        return None;
    }
    let socket = exe_word(socket, windows)?;
    Some(format!("{exe} {CODEX_HOOK_FLAG} {socket} {token}"))
}

/// The `hooks.state` override that trusts SkyeLab's hook in the `hooks/list` `result`: `None` unless the list holds
/// exactly the hook running `command`, enabled, for PreToolUse, from SkyeLab's own `-c` (session flags).
pub(crate) fn trust(result: &Value, command: &str) -> Option<Value> {
    let ours: Vec<&Value> = result["data"]
        .as_array()?
        .iter()
        .flat_map(|d| d["hooks"].as_array().into_iter().flatten())
        .filter(|h| h["command"] == command && h["source"] == "sessionFlags")
        .collect();
    let [h] = ours.as_slice() else {
        return None;
    };
    let ok = h["eventName"] == "preToolUse"
        && h["enabled"] == true
        && h["matcher"] == "*"
        && h["handlerType"] == "command";
    let (key, hash) = (h["key"].as_str()?, h["currentHash"].as_str()?);
    (ok && !hash.is_empty()).then(|| json!({ key: { "trusted_hash": hash } }))
}

#[path = "codex_hook_server.rs"]
mod server;
pub(crate) use server::*;
