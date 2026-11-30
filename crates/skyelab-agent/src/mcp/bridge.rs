//! `skyelab mcp --client <id>`: the stdio bridge an app outside SkyeLab runs as its MCP server. It finds the running
//! SkyeLab through the `endpoint` file in its run dir, makes that server prove it keeps the client's token hash,
//! sends the token (read from SkyeLab's private data dir, never from the command line), then pipes MCP lines both
//! ways. Whatever stops it from connecting, it answers MCP itself with the reason, so the app shows why.

use super::outside::GONE as REVOKED;
use super::proxy::pump;
use super::server::{ENDPOINT, MAX_LINE, PROTOCOL_VERSIONS};
use super::{outside, transport};
use anyhow::{Context as _, Result};
use serde_json::{Value, json};
use skyelab_core::outside_clients as clients;
use std::io::{BufRead as _, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// This bridge doesn't connect again later, so the fix includes restarting it.
const NOT_RUNNING: &str = "SkyeLab isn't running on this machine. Start SkyeLab, then restart this MCP server in \
    your app (it doesn't reconnect). If it still fails, check the app in SkyeLab: Settings → Connected apps.";
const FIX: &str =
    "In SkyeLab, open Settings → Connected apps → Connect an app and use the config it shows.";
/// What every call gets once SkyeLab's end closed.
const CLOSED: &str = "SkyeLab closed this connection: this app was revoked in SkyeLab, or SkyeLab quit. Nothing \
    was done. If it was revoked, make a new connection in SkyeLab (Settings → Connected apps); if SkyeLab quit, start \
    it and restart this MCP server.";
/// The longest handshake line read from a server.
const MAX_REPLY: u64 = 256;
const REPLY_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_ENDPOINT: u64 = 4096;

/// `skyelab mcp`: `args` are what follows `mcp`.
pub fn bridge_main(args: &[String]) -> Result<()> {
    let client = match args {
        [flag, id] if flag == "--client" => Some(id.as_str()),
        _ => None,
    };
    let data = clients::data_dir().context("no platform data dir")?;
    run(
        &clients::runs_root(&data),
        &data,
        client,
        std::io::stdin(),
        std::io::stdout(),
    )
}

/// Connects `client` to the SkyeLab running under `runs`, its token read under `data`, and serves `input`/`output`.
pub fn run(
    runs: &Path,
    data: &Path,
    client: Option<&str>,
    input: impl Read + Send + 'static,
    output: impl Write,
) -> Result<()> {
    let id = client
        .filter(|id| clients::valid_id(id))
        .ok_or_else(|| format!("This MCP server has no valid --client. {FIX}"));
    match id.and_then(|id| connect(runs, data, id).map_err(|r| r.message())) {
        Ok(stream) => pump(stream, CLOSED, input, output),
        Err(why) => serve_alone(why, input, output),
    }
}

/// Why a connection to SkyeLab couldn't serve calls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// The client's token file is gone or isn't one.
    NoToken,
    NotRunning,
    /// SkyeLab doesn't know the client (revoked, denied).
    Gone,
    /// The client has too many connections open.
    Busy,
    /// Something at SkyeLab's address couldn't prove it is SkyeLab.
    Impostor,
    /// No system randomness for the nonce.
    Nonce(String),
}

impl Refusal {
    pub(crate) fn message(&self) -> String {
        match self {
            Refusal::NoToken => format!(
                "SkyeLab has no token for this app (its token file is gone: revoked, or made on another machine). {FIX}"
            ),
            Refusal::NotRunning => NOT_RUNNING.into(),
            Refusal::Gone => REVOKED.into(),
            Refusal::Busy => "This app has too many connections to SkyeLab open; close one.".into(),
            Refusal::Impostor => {
                "A process at SkyeLab's address couldn't prove it is SkyeLab; nothing was sent to it.".into()
            }
            Refusal::Nonce(e) => e.clone(),
        }
    }
}

/// Connects client `id` (a valid id) to the SkyeLab running under `runs`, its token read under `data`: a connection
/// that answered `ok` or `waiting`.
pub(crate) fn connect(runs: &Path, data: &Path, id: &str) -> Result<transport::Conn, Refusal> {
    let token_file = clients::token_path(data, id);
    let token = clients::read_token(&token_file).map_err(|_| Refusal::NoToken)?;
    let owner = Owner::of(&token_file);
    let mut last = None;
    for socket in candidates(runs, &owner) {
        match handshake(&socket, id, &token) {
            Ok(stream) => return Ok(stream),
            // A final answer (past the proof, or no nonce at all): no other candidate is tried.
            Err((why, true)) => return Err(why),
            Err((why, false)) => last = Some(why),
        }
    }
    Err(last.unwrap_or(Refusal::NotRunning))
}

/// Proof, then the token, then the status line. An error's flag says whether it is final (past the proof, or no nonce
/// to start with) or another candidate may still be our SkyeLab.
fn handshake(socket: &Path, id: &str, token: &str) -> Result<transport::Conn, (Refusal, bool)> {
    let fail = |_: std::io::Error| (Refusal::NotRunning, false);
    let stream = transport::connect(socket).map_err(fail)?;
    let _ = stream.set_read_timeout(Some(REPLY_TIMEOUT));
    let mut writer = stream.try_clone().map_err(fail)?;
    let mut reader = BufReader::new(stream.try_clone().map_err(fail)?);
    let nonce = clients::nonce().map_err(|e| (Refusal::Nonce(format!("{e:#}")), true))?;
    writeln!(writer, "outside {id} {nonce}").map_err(fail)?;
    let line = reply(&mut reader).ok_or((Refusal::NotRunning, false))?;
    if line == "unknown" {
        // Not authenticated yet: another candidate may be our SkyeLab.
        return Err((Refusal::Gone, false));
    }
    let proof = line.strip_prefix("proof ").unwrap_or_default();
    // A server that can't prove it keeps our hash is not our SkyeLab: it never sees the token.
    if !clients::same(proof, &clients::proof(&clients::hash(token), &nonce)) {
        return Err((Refusal::Impostor, false));
    }
    let done = |why| (why, true);
    writeln!(writer, "{token}").map_err(|_| done(Refusal::NotRunning))?;
    let status = reply(&mut reader).ok_or(done(Refusal::NotRunning))?;
    let _ = stream.set_read_timeout(None);
    match status.as_str() {
        "ok" | "waiting" => Ok(stream),
        "busy" => Err(done(Refusal::Busy)),
        _ => Err(done(Refusal::Gone)),
    }
}

fn reply(reader: &mut BufReader<transport::Conn>) -> Option<String> {
    let mut line = String::new();
    reader.by_ref().take(MAX_REPLY).read_line(&mut line).ok()?;
    line.ends_with('\n').then(|| line.trim_end().to_owned())
}

/// Who owns SkyeLab's files here: the token file's owner (on unix), which every file of ours must share.
struct Owner(#[cfg(unix)] Option<u32>);

impl Owner {
    fn of(path: &Path) -> Owner {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt as _;
            Owner(std::fs::metadata(path).ok().map(|m| m.uid()))
        }
        #[cfg(not(unix))]
        {
            let _ = path;
            Owner()
        }
    }

    /// `meta` is owned by us with exactly `mode` (unix). Windows has no such check here: the data dir's inherited ACL
    /// and the proof handshake protect the endpoint there.
    fn private(&self, meta: &std::fs::Metadata, mode: u32) -> bool {
        #[cfg(unix)]
        {
            use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
            self.0 == Some(meta.uid()) && meta.permissions().mode() & 0o777 == mode
        }
        #[cfg(not(unix))]
        {
            let _ = (meta, mode);
            true
        }
    }
}

/// The sockets of live SkyeLab runs under `runs`, other than this process, whose endpoint file passes the checks.
fn candidates(runs: &Path, owner: &Owner) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(runs) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|e| {
            let pid = e.file_name().to_str()?.parse::<u32>().ok()?;
            (pid != std::process::id() && transport::alive(pid))
                .then(|| endpoint(&e.path(), pid, owner))?
        })
        .collect()
}

/// The address in `run`'s endpoint file: a regular file (not a link), of ours and 0600 on unix, naming a socket in
/// `run` or in a private `skyelab-*` dir of ours (unix), or this run's pipe (Windows).
fn endpoint(run: &Path, pid: u32, owner: &Owner) -> Option<PathBuf> {
    let file = run.join(ENDPOINT);
    let meta = std::fs::symlink_metadata(&file).ok()?;
    if !meta.is_file() || meta.len() > MAX_ENDPOINT || !owner.private(&meta, 0o600) {
        return None;
    }
    let address = PathBuf::from(std::fs::read_to_string(&file).ok()?.trim());
    let ours = if cfg!(windows) {
        address
            .to_str()?
            .starts_with(&format!(r"\\.\pipe\skyelab-{pid}-"))
    } else {
        let dir = address.parent()?;
        dir == run
            || (dir.file_name()?.to_str()?.starts_with("skyelab-")
                && std::fs::symlink_metadata(dir)
                    .is_ok_and(|m| m.is_dir() && owner.private(&m, 0o700)))
    };
    ours.then_some(address)
}

/// Answers MCP with `why` on every call until `input` ends: the bridge has no SkyeLab connection to pass it to.
fn serve_alone(why: String, input: impl Read, mut output: impl Write) -> Result<()> {
    let mut input = BufReader::new(input);
    loop {
        let mut line = Vec::new();
        let n = input
            .by_ref()
            .take(MAX_LINE + 1)
            .read_until(b'\n', &mut line)
            .context("reading from the app")?;
        if n == 0 {
            return Ok(());
        }
        if n as u64 > MAX_LINE {
            anyhow::bail!("the app sent a line over {MAX_LINE} bytes");
        }
        let Ok(msg) = serde_json::from_slice::<Value>(&line) else {
            continue;
        };
        let (Some(id), Some(method)) = (msg.get("id"), msg.get("method").and_then(Value::as_str))
        else {
            continue; // a notification or a response: nothing to answer
        };
        let answer = match method {
            "initialize" => {
                let asked = msg["params"]["protocolVersion"]
                    .as_str()
                    .unwrap_or_default();
                let version = PROTOCOL_VERSIONS
                    .iter()
                    .find(|v| **v == asked)
                    .unwrap_or(&PROTOCOL_VERSIONS[0]);
                json!({"jsonrpc": "2.0", "id": id, "result": {
                    "protocolVersion": version,
                    "capabilities": {"tools": {"listChanged": false}},
                    "serverInfo": {"name": "skyelab", "version": env!("CARGO_PKG_VERSION")},
                    "instructions": outside::INSTRUCTIONS,
                }})
            }
            "ping" => json!({"jsonrpc": "2.0", "id": id, "result": {}}),
            "tools/list" => {
                json!({"jsonrpc": "2.0", "id": id, "result": {"tools": outside::list()}})
            }
            "tools/call" => json!({"jsonrpc": "2.0", "id": id,
                "result": {"content": [{"type": "text", "text": why}], "isError": true}}),
            _ => {
                json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "method not found"}})
            }
        };
        writeln!(output, "{answer}")
            .and_then(|()| output.flush())
            .context("writing to the app")?;
    }
}
