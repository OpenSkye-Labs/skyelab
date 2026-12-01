//! The listener (a unix socket or a named pipe, see `transport`), the grants (one-use tokens), and the JSON-RPC loop.

use super::transport::{self, Conn};
use super::{Caller, Host, Proxy, SOCKET_ENV, TOKEN_ENV, tools};
use anyhow::{Context as _, Result};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Longest JSON-RPC line read; a longer one closes the connection.
pub(super) const MAX_LINE: u64 = 1 << 20;
/// A token line is 64 hex chars; anything much longer is not one.
const MAX_TOKEN_LINE: u64 = 128;
/// The proxy sends its token right away; a silent connection is dropped.
const TOKEN_TIMEOUT: Duration = Duration::from_secs(5);
pub(super) const PROTOCOL_VERSIONS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];

struct Entry {
    caller: Caller,
    config: PathBuf,
    /// A connection took this token; a second one is refused.
    used: bool,
    /// That connection, shut down when the grant drops.
    conn: Option<Conn>,
}

pub(super) struct Inner {
    dir: PathBuf,
    /// Where the proxy connects: the socket's path, or the pipe's name on Windows.
    socket: PathBuf,
    /// The short private dir holding `socket` when `<dir>/mcp.sock` is too long a path; removed on drop.
    socket_dir: Option<PathBuf>,
    grants: Mutex<HashMap<u64, (String, Entry)>>,
    next: AtomicU64,
    stop: AtomicBool,
    /// Live outside connections: id → (client id, the connection, cut on revoke).
    outside: Mutex<HashMap<u64, (String, Conn)>>,
}

impl Inner {
    fn outside(&self) -> MutexGuard<'_, HashMap<u64, (String, Conn)>> {
        self.outside.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Registers an outside connection for `client`. `None` (answered as `busy`) at the cap, or when the connection
    /// can't be cloned.
    pub(super) fn add_outside(&self, client: &str, conn: &Conn) -> Option<u64> {
        use super::outside_conn::{MAX_PER_CLIENT, MAX_TOTAL};
        let mut live = self.outside();
        let mine = live.values().filter(|(c, _)| c == client).count();
        if mine >= MAX_PER_CLIENT || live.len() >= MAX_TOTAL {
            return None;
        }
        let id = self.next.fetch_add(1, Ordering::SeqCst);
        live.insert(id, (client.to_owned(), conn.try_clone().ok()?));
        Some(id)
    }

    pub(super) fn has_outside(&self, id: u64) -> bool {
        self.outside().contains_key(&id)
    }

    /// Takes the connection back so the socket really closes when its thread ends.
    pub(super) fn remove_outside(&self, id: u64) {
        self.outside().remove(&id);
    }

    fn grants(&self) -> MutexGuard<'_, HashMap<u64, (String, Entry)>> {
        // A panic while holding the map leaves plain data behind, still consistent.
        self.grants.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Listens on `<dir>/mcp.sock` (unix) or a per-run named pipe (Windows) until dropped.
pub struct Server {
    inner: Arc<Inner>,
}

/// One agent session's right to call the tools. Dropping it revokes the token (and cuts its connection) and
/// deletes its config file.
pub struct Grant {
    inner: Arc<Inner>,
    id: u64,
    token: String,
    config: PathBuf,
}

impl Server {
    /// Binds the socket in `dir`, made private (0700) first; on Windows a pipe only this user can open.
    pub fn start(dir: &Path, host: Arc<dyn Host>) -> Result<Server> {
        // Emptied first: a crashed run with the same pid may have left grant files behind.
        match std::fs::remove_dir_all(dir) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(e).with_context(|| format!("clearing {}", dir.display()));
            }
            _ => {}
        }
        transport::private_dir(dir)?;
        let (listener, socket, socket_dir) = transport::bind(dir, &random_token())?;
        let inner = Arc::new(Inner {
            dir: dir.to_owned(),
            socket,
            socket_dir,
            grants: Mutex::new(HashMap::new()),
            next: AtomicU64::new(0),
            stop: AtomicBool::new(false),
            outside: Mutex::new(HashMap::new()),
        });
        write_endpoint(dir, &inner.socket)?;
        let accept = inner.clone();
        std::thread::Builder::new()
            .name("skyelab-mcp-accept".into())
            .spawn(move || {
                loop {
                    let stream = listener.accept().map(|(conn, _)| conn);
                    if accept.stop.load(Ordering::SeqCst) {
                        break;
                    }
                    let Ok(stream) = stream else {
                        // EMFILE and friends: back off instead of spinning.
                        std::thread::sleep(Duration::from_millis(100));
                        continue;
                    };
                    let (inner, host) = (accept.clone(), host.clone());
                    let _ = std::thread::Builder::new()
                        .name("skyelab-mcp-conn".into())
                        .spawn(move || serve(stream, &inner, host.as_ref()));
                }
            })
            .context("spawning the MCP accept thread")?;
        Ok(Server { inner })
    }

    pub fn socket_path(&self) -> &Path {
        &self.inner.socket
    }

    /// Cuts every live connection of outside client `id` (revoked or denied): its bridge answers from then on.
    pub fn cut_outside(&self, id: &str) {
        let cut: Vec<Conn> = {
            let mut live = self.inner.outside();
            let ids: Vec<u64> = live
                .iter()
                .filter(|(_, (c, _))| c == id)
                .map(|(k, _)| *k)
                .collect();
            ids.into_iter()
                .filter_map(|k| live.remove(&k))
                .map(|(_, conn)| conn)
                .collect()
        };
        for conn in cut {
            let _ = conn.shutdown(std::net::Shutdown::Both);
        }
    }

    /// Grants that are still live (their agents haven't ended).
    pub fn active_grants(&self) -> usize {
        self.inner.grants().len()
    }

    /// A new one-use token for `caller`, and a private `--mcp-config` file that runs `proxy` with it.
    pub fn grant(&self, caller: Caller, proxy: &Proxy) -> Result<Grant> {
        let token = random_token();
        let id = self.inner.next.fetch_add(1, Ordering::SeqCst);
        let config = self.inner.dir.join(format!("grant-{id}.json"));
        let socket = self
            .inner
            .socket
            .to_str()
            .context("the socket path is not UTF-8")?;
        let json = json!({
            "mcpServers": {
                "skyelab": {
                    "type": "stdio",
                    "command": proxy.program,
                    "args": proxy.args,
                    "env": { SOCKET_ENV: socket, TOKEN_ENV: token },
                }
            }
        });
        let mut file = transport::create_private_file(&config)
            .with_context(|| format!("creating {}", config.display()))?;
        let text = serde_json::to_string_pretty(&json).context("encoding the MCP config")?;
        file.write_all(text.as_bytes())
            .with_context(|| format!("writing {}", config.display()))?;
        self.inner.grants().insert(
            id,
            (
                token.clone(),
                Entry {
                    caller,
                    config: config.clone(),
                    used: false,
                    conn: None,
                },
            ),
        );
        Ok(Grant {
            inner: self.inner.clone(),
            id,
            token,
            config,
        })
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.inner.stop.store(true, Ordering::SeqCst);
        let _ = std::fs::remove_file(self.inner.dir.join(ENDPOINT));
        let _ = transport::connect(&self.inner.socket); // wakes the accept loop so it sees `stop`
        transport::cleanup(&self.inner.socket, self.inner.socket_dir.as_deref());
    }
}

impl Grant {
    pub fn token(&self) -> &str {
        &self.token
    }

    /// The file to pass as `--mcp-config`. Deleted once the agent's proxy connects.
    pub fn config_path(&self) -> &Path {
        &self.config
    }
}

impl Drop for Grant {
    fn drop(&mut self) {
        let entry = self.inner.grants().remove(&self.id);
        if let Some(conn) = entry.and_then(|(_, e)| e.conn) {
            let _ = conn.shutdown(std::net::Shutdown::Both);
        }
        let _ = std::fs::remove_file(&self.config);
    }
}

/// 64 hex chars from the OS's CSPRNG (two v4 uuids: 244 random bits).
pub(crate) fn random_token() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}

/// Equal-time comparison, so response timing doesn't reveal how much of a token matched.
pub(crate) fn same(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0, |acc, (x, y)| acc | (x ^ y))
            == 0
}

/// Takes the grant `token` names, once: marks it used and deletes its config file.
fn claim(inner: &Inner, token: &str, conn: &Conn) -> Option<(u64, Caller)> {
    let mut grants = inner.grants();
    let (id, (_, entry)) = grants
        .iter_mut()
        .find(|(_, (t, e))| !e.used && same(t, token))?;
    entry.used = true;
    entry.conn = conn.try_clone().ok();
    let _ = std::fs::remove_file(&entry.config);
    Some((*id, entry.caller.clone()))
}

/// Reads one line of at most `max` bytes. `None` at EOF, on an error, or for an oversized line.
pub(super) fn read_line(reader: &mut BufReader<Conn>, max: u64) -> Option<String> {
    let mut buf = Vec::new();
    match reader.by_ref().take(max + 1).read_until(b'\n', &mut buf) {
        Ok(0) | Err(_) => None,
        Ok(n) if n as u64 > max => None,
        Ok(_) => String::from_utf8(buf).ok(),
    }
}

/// The token line, which must arrive whole within [`TOKEN_TIMEOUT`] of connecting, not per read: a client
/// dripping a byte at a time can't hold the connection.
pub(super) fn read_token(reader: &mut BufReader<Conn>) -> Option<String> {
    let deadline = Instant::now() + TOKEN_TIMEOUT;
    let mut buf = Vec::new();
    loop {
        let left = deadline
            .checked_duration_since(Instant::now())
            .filter(|d| !d.is_zero())?;
        reader.get_ref().set_read_timeout(Some(left)).ok()?;
        let chunk = reader.fill_buf().ok()?;
        if chunk.is_empty() {
            return None; // EOF
        }
        let end = chunk.iter().position(|b| *b == b'\n');
        let take = end.map_or(chunk.len(), |i| i + 1);
        buf.extend_from_slice(&chunk[..take]);
        reader.consume(take);
        if buf.len() as u64 > MAX_TOKEN_LINE {
            return None;
        }
        if end.is_some() {
            return String::from_utf8(buf).ok();
        }
    }
}

fn serve(stream: Conn, inner: &Inner, host: &dyn Host) {
    let mut claimed = None;
    serve_until_closed(stream, inner, host, &mut claimed);
    // The grant holds a clone (to cut the connection); take it back so the socket really closes.
    if let Some(id) = claimed
        && let Some((_, entry)) = inner.grants().get_mut(&id)
    {
        entry.conn = None;
    }
}

fn serve_until_closed(stream: Conn, inner: &Inner, host: &dyn Host, claimed: &mut Option<u64>) {
    let Ok(mut writer) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(stream);
    let Some(token) = read_token(&mut reader) else {
        return;
    };
    if token.starts_with("outside ") {
        return super::outside_conn::serve(&token, reader, writer, inner, host);
    }
    let Some((id, caller)) = claim(inner, token.trim_end(), &writer) else {
        return; // unknown, used or revoked: say nothing
    };
    *claimed = Some(id);
    let _ = reader.get_ref().set_read_timeout(None);
    // shortcut: one request at a time per connection, so a wait_thread delays the agent's parallel calls; spawn per request if that hurts.
    while let Some(line) = read_line(&mut reader, MAX_LINE) {
        if !inner.grants().contains_key(&id) {
            return; // the agent ended; its connection goes with it
        }
        if line.trim().is_empty() {
            continue;
        }
        let granted = || inner.grants().contains_key(&id);
        let Some(answer) = respond(host, &caller, &line, &granted) else {
            continue;
        };
        if !inner.grants().contains_key(&id) {
            return; // revoked while the call ran (a long wait_thread): the answer goes nowhere
        }
        if writeln!(writer, "{answer}")
            .and_then(|()| writer.flush())
            .is_err()
        {
            return;
        }
    }
}

/// A screenshot answer as MCP content: its `image` field (`{data, mimeType}`) as an image block, then the rest
/// as JSON text. Only `browser_screenshot`, `device_screenshot` and `html_preview` come here: an eval's page value may have an `image` key of its own.
fn image_content(mut answer: Value) -> Value {
    let image = answer.as_object_mut().and_then(|o| o.remove("image"));
    let text = json!({"type": "text", "text": answer.to_string()});
    match image {
        Some(image) => json!([
            {"type": "image", "data": image["data"], "mimeType": image["mimeType"]},
            text,
        ]),
        None => json!([text]),
    }
}

pub(super) fn rpc_error(id: Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

/// The answer to one JSON-RPC message, or `None` for a notification.
#[cfg_attr(feature = "hotpath", hotpath::measure)]
fn respond(
    host: &dyn Host,
    caller: &Caller,
    line: &str,
    granted: &dyn Fn() -> bool,
) -> Option<Value> {
    let Ok(msg) = serde_json::from_str::<Value>(line) else {
        return Some(rpc_error(Value::Null, -32700, "parse error"));
    };
    let Some(method) = msg.get("method").and_then(Value::as_str) else {
        return Some(rpc_error(Value::Null, -32600, "invalid request"));
    };
    let id = msg.get("id")?.clone(); // no id: a notification, never answered
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    let result = match method {
        "initialize" => {
            let asked = params["protocolVersion"].as_str().unwrap_or_default();
            let version = PROTOCOL_VERSIONS
                .iter()
                .find(|v| **v == asked)
                .unwrap_or(&PROTOCOL_VERSIONS[0]);
            json!({
                "protocolVersion": version,
                "capabilities": {"tools": {"listChanged": false}},
                "serverInfo": {"name": "skyelab", "version": env!("CARGO_PKG_VERSION")},
                "instructions": "Delegate work to other SkyeLab threads. You can only reach projects bound \
                    to your own account. Drive a SkyeLab browser tab (http and https only) with the browser_ tools, and a simulator or emulator \
                    with the device_ tools. Show a visual reply (chart, diagram, mockup) with html_render.",
            })
        }
        "ping" => json!({}),
        "tools/list" if host.limited(caller) => json!({"tools": super::outside::local_tools()}),
        "tools/list" => json!({"tools": tools::list()}),
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or_default();
            // The agent picks the name: the log and the span get at most 64 chars of it.
            let logged: String = name.chars().take(64).collect();
            let _span = tracing::info_span!("mcp.tool", tool = %logged).entered();
            let started = std::time::Instant::now();
            let limited = || host.limited(caller);
            let answer = if (super::outside::in_app_only(name)
                || params["arguments"].get("machine").is_some())
                && limited()
            {
                Err(format!(
                    "{name} is not available to threads an app outside SkyeLab started; they reach this machine's \
                     threads only"
                ))
            } else {
                tools::parse(name, &params["arguments"])
                    .and_then(|tool| host.call_granted(caller, tool, granted))
            };
            // The tool's name, time and outcome only: its input and answer can hold prompts and page text.
            skyelab_core::debug::record(|| {
                let entry = skyelab_core::debug::Entry::new(skyelab_core::debug::Kind::Mcp, logged)
                    .ms(started.elapsed());
                match &answer {
                    Ok(_) => entry,
                    Err(_) => entry.failed("the tool returned an error"),
                }
            });
            match answer {
                Ok(v)
                    if name == "browser_screenshot"
                        || name == "device_screenshot"
                        || name == "html_preview" =>
                {
                    json!({"content": image_content(v), "isError": false})
                }
                Ok(v) => {
                    json!({"content": [{"type": "text", "text": v.to_string()}], "isError": false})
                }
                Err(e) => json!({"content": [{"type": "text", "text": e}], "isError": true}),
            }
        }
        _ => return Some(rpc_error(id, -32601, "method not found")),
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

/// Removes `<root>/<pid>` dirs of SkyeLab runs that are gone: a crash or a kill skips `Drop`, which would leave
/// dead sockets and config files of dead tokens behind.
pub fn remove_stale_runs(root: &Path) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|n| n.parse::<u32>().ok())
        else {
            continue;
        };
        if pid != std::process::id() && !transport::alive(pid) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// The file in the run dir naming where this server listens, for `skyelab mcp` to find.
pub(super) const ENDPOINT: &str = "endpoint";

/// Writes [`ENDPOINT`] through a random temp file (created exclusively, 0600) and a rename.
fn write_endpoint(dir: &Path, socket: &Path) -> Result<()> {
    let mut tmp = tempfile::Builder::new()
        .prefix(".endpoint.")
        .tempfile_in(dir)
        .context("creating the endpoint file")?;
    tmp.write_all(socket.to_string_lossy().as_bytes())
        .context("writing the endpoint file")?;
    tmp.persist(dir.join(ENDPOINT))
        .map_err(|e| e.error)
        .context("saving the endpoint file")?;
    Ok(())
}
