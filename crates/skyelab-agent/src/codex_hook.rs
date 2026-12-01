//! Codex's PreToolUse hook (#131). Codex runs safe commands, and everything in Full access, without asking SkyeLab,
//! and its hooks can only deny, never ask (an "ask" answer fails and lets the call run). So for a call whose input
//! holds a hidden bidi, zero-width or tag character, SkyeLab's hook asks the user itself: it connects to the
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
/// The longest token line SkyeLab reads.
#[cfg(unix)]
const MAX_TOKEN_LINE: u64 = 256;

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
    std::thread::spawn(move || {
        std::thread::sleep(wait);
        reply(Some(deny(DENIED)));
        std::process::exit(0);
    });
    let mut input = Vec::new();
    let read = std::io::stdin()
        .lock()
        .take(MAX_INPUT + 1)
        .read_to_end(&mut input);
    reply(match (read, args) {
        (Ok(n), [socket, token]) if n as u64 <= MAX_INPUT => {
            answer(&input, |v| ask(Path::new(socket), token, v, wait))
        }
        _ => Some(deny(UNREADABLE)),
    });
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

#[cfg(unix)]
fn connect(socket: &Path) -> std::io::Result<Conn> {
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

/// A Codex process's hook state: the `hooks/list` request held before the thread opens (its id, the hook's command,
/// the `thread/start` waiting for it), and the hook asks waiting for the user, by id.
#[derive(Default)]
pub(crate) struct Asks {
    pub(crate) pending: Option<(u64, String, Value)>,
    pub(crate) open: std::collections::BTreeMap<String, flume::Sender<bool>>,
    pub(crate) seq: u64,
}

/// The session's end of the hook: a private socket, its token, and the asks it raised.
pub(crate) struct Server {
    pub(crate) socket: PathBuf,
    pub(crate) token: String,
    dir: PathBuf,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    agent: std::sync::Arc<std::sync::OnceLock<u32>>,
}

/// Registers a hook ask: its id and where its answer arrives, or `None` when too many are open.
pub(crate) type Open = dyn Fn() -> Option<(String, flume::Receiver<bool>)> + Send + Sync;

/// A Codex client state shared by the reader thread, the session and the hook listener.
type Shared = std::sync::Arc<std::sync::Mutex<crate::codex::Codex>>;

/// A Codex launch with the hook. Call [`Server::agent_started`] with codex's pid once it runs.
pub(crate) struct Launch {
    pub(crate) server: Server,
    /// The `-c` arguments for codex.
    pub(crate) args: [String; 4],
    pub(crate) state: Shared,
    /// What opens the thread ([`crate::codex::Codex::open`]).
    pub(crate) opening: Vec<String>,
}

pub(crate) fn launch(
    dir: &Path,
    resume: Option<&str>,
    mcp: Option<Value>,
    mode: crate::Mode,
    pick: crate::codex::Pick,
    nonce: String,
    events: flume::WeakSender<Event>,
) -> anyhow::Result<Launch> {
    use anyhow::Context as _;
    let slot: std::sync::Arc<std::sync::OnceLock<Shared>> = std::sync::Arc::default();
    let opener = slot.clone();
    let server = Server::start(Sink {
        agent: std::sync::Arc::default(),
        events,
        open: Box::new(move || {
            let state = opener.get()?;
            let mut c = state.lock().unwrap_or_else(|e| e.into_inner());
            c.open_hook_ask()
        }),
    })?;
    let exe = crate::pre_tool_hook::own_exe()?;
    let socket = server
        .socket
        .to_str()
        .context("the hook's socket path isn't UTF-8")?;
    let (args, command) = config_args(&exe, socket, &server.token)
        .zip(command(&exe, socket, &server.token))
        .context("SkyeLab's own path can't be used as the hidden-character hook")?;
    let (mut state, opening) = crate::codex::Codex::open(dir, resume, mcp, mode, pick, command);
    state.nonce = nonce;
    let state = std::sync::Arc::new(std::sync::Mutex::new(state));
    let _ = slot.set(state.clone()); // set once, here
    Ok(Launch {
        server,
        args,
        state,
        opening,
    })
}

/// What the listener needs from the session: who the agent is, and where asks go.
pub(crate) struct Sink {
    /// The Codex process: set once it's spawned. Until then no connection is served.
    pub(crate) agent: std::sync::Arc<std::sync::OnceLock<u32>>,
    pub(crate) events: flume::WeakSender<Event>,
    pub(crate) open: Box<Open>,
}

impl Server {
    /// Codex runs as `pid`: from now on its tree's connections are served.
    pub(crate) fn agent_started(&self, pid: u32) {
        let _ = self.agent.set(pid);
    }

    /// Listens in a fresh private dir.
    #[cfg(unix)]
    pub(crate) fn start(sink: Sink) -> anyhow::Result<Server> {
        use anyhow::Context as _;
        let token = crate::mcp::random_token();
        let dir = private_dir(&token)?;
        let socket = dir.join("h.sock");
        let listener =
            skyelab_core::process::exclusive(|| std::os::unix::net::UnixListener::bind(&socket))
                .with_context(|| format!("listening on {}", socket.display()))?;
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (want, stopped, agent) = (token.clone(), stop.clone(), sink.agent.clone());
        let sink = std::sync::Arc::new(sink);
        std::thread::Builder::new()
            .name("skyelab-codex-hook".into())
            .spawn(move || {
                for conn in listener.incoming() {
                    if stopped.load(std::sync::atomic::Ordering::SeqCst) {
                        break;
                    }
                    let Ok(conn) = conn else { continue };
                    let (want, sink) = (want.clone(), sink.clone());
                    let _ = std::thread::Builder::new()
                        .name("skyelab-codex-hook-ask".into())
                        .spawn(move || serve(conn, &want, &sink));
                }
            })
            .context("starting the hidden-character hook listener")?;
        Ok(Server {
            socket,
            token,
            dir,
            stop,
            agent,
        })
    }

    /// Windows: no listener (see [`connect`]); the hook denies every hidden call.
    #[cfg(not(unix))]
    pub(crate) fn start(sink: Sink) -> anyhow::Result<Server> {
        let Sink {
            agent,
            events,
            open,
        } = sink;
        drop((events, open));
        Ok(Server {
            socket: PathBuf::from("-"),
            token: "-".into(),
            dir: PathBuf::new(),
            stop: std::sync::Arc::default(),
            agent,
        })
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::SeqCst);
        // Wakes the accept loop so it sees the stop.
        let _ = connect(&self.socket);
        if !self.dir.as_os_str().is_empty() {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }
}

/// A fresh dir only this user can open, short enough for a socket path: the temp dir, else `/tmp`.
#[cfg(unix)]
fn private_dir(random: &str) -> anyhow::Result<PathBuf> {
    use anyhow::{Context as _, bail};
    use std::os::unix::fs::{DirBuilderExt as _, MetadataExt as _, PermissionsExt as _};
    let name = format!("skyelab-hook-{}", &random[..16]);
    let tmp = std::env::temp_dir().join(&name);
    // sun_path holds 104 bytes on macOS; `h.sock` and the NUL take 8.
    let dir = if tmp.as_os_str().len() <= 96 {
        tmp
    } else {
        Path::new("/tmp").join(name)
    };
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&dir)
        .with_context(|| format!("creating {}", dir.display()))?;
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))
        .with_context(|| format!("making {} private", dir.display()))?;
    let meta = std::fs::symlink_metadata(&dir).context("checking the hook dir")?;
    if !meta.is_dir()
        || meta.permissions().mode() & 0o777 != 0o700
        || meta.uid() != rustix::process::getuid().as_raw()
    {
        bail!("{} is not a private dir of ours", dir.display());
    }
    Ok(dir)
}

/// One connection: the token, the caller's place in the agent's tree, then one ask. Anything wrong: no card, the
/// connection closes (the hook denies).
#[cfg(unix)]
fn serve(conn: Conn, want: &str, sink: &Sink) {
    let Some(&agent) = sink.agent.get() else {
        return;
    };
    if !peer_pid(&conn).is_some_and(|pid| crate::reap::descends_from(pid, agent)) {
        return;
    }
    let _ = conn.set_read_timeout(Some(ACK));
    let Ok(writer) = conn.try_clone() else {
        return;
    };
    let mut r = BufReader::new(conn);
    let mut token = String::new();
    if (&mut r).take(MAX_TOKEN_LINE).read_line(&mut token).is_err()
        || !crate::mcp::same_token(token.trim_end_matches('\n'), want)
    {
        return;
    }
    let mut line = String::new();
    if (&mut r)
        .take(MAX_ASK as u64 + 1)
        .read_line(&mut line)
        .is_err()
        || !line.ends_with('\n')
    {
        return;
    }
    let Ok(v) = serde_json::from_str::<Value>(&line) else {
        return;
    };
    // Only a call the hook had to ask about gets a card.
    if hidden_in(&v) != Some(true) {
        return;
    }
    let Some((id, answer)) = (sink.open)() else {
        return;
    };
    let mut w = writer;
    if w.write_all(b"ack\n").is_err() {
        return; // the ask stays open until its turn ends; nobody waits on it
    }
    let Some(events) = sink.events.upgrade() else {
        return;
    };
    let tool = v["tool_name"].as_str().unwrap_or("tool").to_owned();
    let _ = events.send(Event::Permission {
        id,
        tool,
        input: v["tool_input"].clone(),
    });
    drop(events);
    // Dropped unanswered (withdrawn, the session gone): deny.
    let allowed = answer.recv().unwrap_or(false);
    let _ = w.write_all(if allowed { b"allow\n" } else { b"deny\n" });
}

/// The pid of the process at the other end of `conn`.
#[cfg(unix)]
fn peer_pid(conn: &Conn) -> Option<u32> {
    #[cfg(target_vendor = "apple")]
    let pid = nix::sys::socket::getsockopt(conn, nix::sys::socket::sockopt::LocalPeerPid).ok()?;
    #[cfg(any(target_os = "linux", target_os = "android"))]
    let pid = nix::sys::socket::getsockopt(conn, nix::sys::socket::sockopt::PeerCredentials)
        .ok()?
        .pid();
    #[cfg(not(any(target_vendor = "apple", target_os = "linux", target_os = "android")))]
    let pid: i32 = {
        let _ = conn;
        return None;
    };
    u32::try_from(pid).ok()
}
