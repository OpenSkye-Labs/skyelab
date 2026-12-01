//! The session's end of the Codex hook: the per-process listener, the asks it raises and the launch that wires it.

use super::*;

/// Most connections served at once per process (waiting asks included).
#[cfg(unix)]
const MAX_SERVING: usize = 2 * MAX_OPEN;
/// The longest token line SkyeLab reads.
#[cfg(unix)]
const MAX_TOKEN_LINE: u64 = 256;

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

/// Raises a hook ask for (`tool`, `input`) and shows it, in one step under the client state's lock, so a turn's end
/// can't withdraw it in between: where its answer arrives, or `None` when too many are open or nobody listens.
pub(crate) type Open = dyn Fn(String, Value) -> Option<flume::Receiver<bool>> + Send + Sync;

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
        open: Box::new(move |tool, input| {
            let state = opener.get()?;
            let mut c = state.lock().unwrap_or_else(|e| e.into_inner());
            let events = events.upgrade()?;
            let (id, answer) = c.open_hook_ask()?;
            let _ = events.send(Event::Permission { id, tool, input });
            Some(answer)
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
        let dir = private_dir(&uuid::Uuid::new_v4().simple().to_string())?;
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
                use std::sync::atomic::Ordering::SeqCst;
                let serving = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
                for conn in listener.incoming() {
                    if stopped.load(SeqCst) {
                        break;
                    }
                    let Ok(conn) = conn else {
                        // Out of descriptors: don't spin on an accept that fails at once.
                        std::thread::sleep(Duration::from_millis(100));
                        continue;
                    };
                    // Dropped (the hook denies) past the cap: a flood can't take SkyeLab's threads.
                    if serving.fetch_add(1, SeqCst) >= MAX_SERVING {
                        serving.fetch_sub(1, SeqCst);
                        continue;
                    }
                    let (want, sink, count) = (want.clone(), sink.clone(), serving.clone());
                    let spawned = std::thread::Builder::new()
                        .name("skyelab-codex-hook-ask".into())
                        .spawn(move || {
                            serve(conn, &want, &sink);
                            count.fetch_sub(1, SeqCst);
                        });
                    if spawned.is_err() {
                        serving.fetch_sub(1, SeqCst);
                    }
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
        let Sink { agent, open } = sink;
        drop(open);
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
    // One deadline for the token and the ask together, so a slow writer can't hold the thread.
    let until = Instant::now() + ACK;
    let left = || {
        until
            .saturating_duration_since(Instant::now())
            .max(Duration::from_millis(1))
    };
    let _ = conn.set_read_timeout(Some(left()));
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
    let _ = r.get_ref().set_read_timeout(Some(left()));
    let mut line = String::new();
    if Instant::now() >= until
        || (&mut r)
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
    let mut w = writer;
    if w.write_all(b"ack\n").is_err() {
        return;
    }
    let tool = v["tool_name"].as_str().unwrap_or("tool").to_owned();
    let Some(answer) = (sink.open)(tool, v["tool_input"].clone()) else {
        return;
    };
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
