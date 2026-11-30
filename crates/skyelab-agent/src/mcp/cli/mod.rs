//! `skyelab project …` / `skyelab thread …`: the command-line client. It is an outside app of the kind
//! `Kind::Cli`: it finds its client in settings.toml, connects through [`bridge::connect`] (the same discovery, proof
//! and token as `skyelab mcp`), then speaks MCP's `tools/call` to the outside tools, so every account rule the app
//! applies to outside apps applies here. It creates nothing in SkyeLab's dirs and never logs what it sends or gets.

mod args;
mod output;

pub use args::{Cli, Command, Project, Text, USAGE, parse};
pub use output::clean;

use super::bridge::{self, Refusal};
use super::outside::{GONE, REVOKED, WAITING};
use super::server::MAX_LINE;
use super::transport::Conn;
use serde_json::{Value, json};
use skyelab_core::AccountsConfig;
use skyelab_core::AppSettings;
use skyelab_core::outside_clients as clients;
use std::io::{BufRead as _, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Exit codes.
pub mod exit {
    pub const OK: i32 = 0;
    /// The waited turn ended in an error, or something unexpected failed.
    pub const FAILED: i32 = 1;
    pub const USAGE: i32 = 2;
    /// The user hasn't allowed this connection in SkyeLab yet.
    pub const WAITING: i32 = 3;
    /// No CLI connection for the account, or it was revoked or denied.
    pub const NOT_CONNECTED: i32 = 4;
    pub const NOT_RUNNING: i32 = 5;
    /// SkyeLab refused the request: the account rules, a thread this connection didn't start, bad input.
    pub const REFUSED: i32 = 6;
    pub const TIMED_OUT: i32 = 7;
}

/// The longest prompt or message, as the tools take it.
const MAX_TEXT: usize = 100_000;
/// `wait_thread` slices for `thread wait` and `show --follow`.
const WAIT_SLICE_S: u64 = super::outside::MAX_WAIT_S;
const FOLLOW_SLICE_S: u64 = 2;

/// Where SkyeLab keeps what the CLI reads.
#[derive(Debug, Clone)]
pub struct Dirs {
    /// The data dir: token files and the running app's endpoint.
    pub data: PathBuf,
    pub settings: PathBuf,
    pub accounts: PathBuf,
}

impl Dirs {
    /// This build's dirs. Debug builds only: `SKYELAB_CLI_DIRS=<dir>` puts all three under `<dir>` (tests; Windows'
    /// known folders ignore `HOME`). Never in a release build, where it could point the CLI at a server of anyone's.
    pub fn of_this_build() -> Option<Dirs> {
        #[cfg(debug_assertions)]
        if let Some(dir) = std::env::var_os("SKYELAB_CLI_DIRS") {
            let dir = PathBuf::from(dir);
            return Some(Dirs {
                data: dir.join("data"),
                settings: dir.join("settings.toml"),
                accounts: dir.join("accounts.toml"),
            });
        }
        Some(Dirs {
            data: clients::data_dir()?,
            settings: AppSettings::default_path()?,
            accounts: AccountsConfig::default_path()?,
        })
    }
}

/// The exit code for a tool's error text.
pub fn classify(error: &str) -> i32 {
    if error.contains(WAITING) {
        exit::WAITING
    } else if error.contains(GONE) || error.contains(REVOKED) {
        exit::NOT_CONNECTED
    } else {
        exit::REFUSED
    }
}

/// Whether `args` (after the program name) are a CLI command: the first word past the global flags is `thread` or
/// `project`.
pub fn is_cli(args: &[std::ffi::OsString]) -> bool {
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.to_str() {
            Some("--json") => {}
            Some("--account") => {
                it.next();
            }
            Some(w) => return w == "thread" || w == "project",
            None => return false,
        }
    }
    false
}

/// `skyelab thread …` from the real process: its args, folder and stdio.
pub fn main() -> i32 {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let (mut out, mut err) = (std::io::stdout().lock(), std::io::stderr().lock());
    let Some(dirs) = Dirs::of_this_build() else {
        let _ = writeln!(
            err,
            "skyelab: this system has no data or config folder for SkyeLab"
        );
        return exit::FAILED;
    };
    let cwd = std::env::current_dir().unwrap_or_default();
    run(
        &args,
        &dirs,
        &cwd,
        &mut std::io::stdin().lock(),
        &mut out,
        &mut err,
    )
}

/// A failure: the exit code and what to tell the user.
struct Fail(i32, String);

impl Fail {
    fn usage(why: impl Into<String>) -> Fail {
        Fail(exit::USAGE, why.into())
    }
}

/// Runs one command line. Write errors (a closed pipe) are ignored: the exit code still says what happened.
pub fn run(
    args: &[String],
    dirs: &Dirs,
    cwd: &Path,
    stdin: &mut dyn Read,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let cli = match parse(args) {
        Ok(cli) => cli,
        Err(why) => {
            let _ = writeln!(err, "skyelab: {}\n\n{USAGE}", clean(&why, false));
            return exit::USAGE;
        }
    };
    if cli.command == Command::Help {
        let _ = writeln!(out, "{USAGE}");
        return exit::OK;
    }
    let mut printer = Printer {
        out,
        json: cli.json,
    };
    match execute(&cli, dirs, cwd, stdin, &mut printer) {
        Ok(code) => code,
        Err(Fail(code, why)) => {
            let _ = writeln!(err, "skyelab: {}", clean(&why, false));
            code
        }
    }
}

struct Printer<'a> {
    out: &'a mut dyn Write,
    json: bool,
}

impl Printer<'_> {
    /// `value` as one JSON line with `--json`, else `human(value)`.
    fn print(&mut self, value: &Value, human: impl FnOnce(&Value) -> String) {
        let text = if self.json {
            format!("{}\n", sorted(value))
        } else {
            human(value)
        };
        let _ = self.out.write_all(clean(&text, self.json).as_bytes());
        let _ = self.out.flush();
    }
}

/// `value` with every object's keys sorted: `--json` stays the same whatever order the app wrote, and whether or not
/// the build turned on serde_json's `preserve_order`.
fn sorted(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            Value::Object(
                keys.into_iter()
                    .map(|k| (k.clone(), sorted(&map[k])))
                    .collect(),
            )
        }
        Value::Array(items) => Value::Array(items.iter().map(sorted).collect()),
        other => other.clone(),
    }
}

fn execute(
    cli: &Cli,
    dirs: &Dirs,
    cwd: &Path,
    stdin: &mut dyn Read,
    p: &mut Printer,
) -> Result<i32, Fail> {
    // Read and check the text before connecting, so a bad one never raises anything in SkyeLab.
    let text = match &cli.command {
        Command::ThreadStart { prompt: t, .. } | Command::ThreadSend { text: t, .. } => {
            Some(read_text(t, stdin)?)
        }
        _ => None,
    };
    let mut s = Session::open(dirs, cli.account.as_deref(), cwd)?;
    let text = text.unwrap_or_default();
    match &cli.command {
        Command::Help => Ok(exit::OK),
        Command::ProjectList => {
            let v = s.call("list_projects", json!({}))?;
            p.print(&v, output::projects);
            Ok(exit::OK)
        }
        Command::ThreadList { project } => {
            let v = s.call("list_threads", json!({"project_id": project}))?;
            p.print(&v, output::threads);
            Ok(exit::OK)
        }
        Command::ThreadStart {
            project,
            worktree,
            request_id,
            ..
        } => {
            let project_id = match project {
                Some(Project::Id(id)) => *id,
                Some(Project::Path(path)) => s.project_at(&cwd.join(path))?,
                None => s.project_at(cwd)?,
            };
            let request_id = match request_id {
                Some(r) => r.clone(),
                None => clients::nonce().map_err(|e| Fail(exit::FAILED, format!("{e:#}")))?[..16]
                    .to_owned(),
            };
            let args = json!({"project_id": project_id, "prompt": text, "worktree": worktree, "request_id": request_id});
            let v = s.call("start_thread", args).map_err(|Fail(code, why)| {
                if code == exit::NOT_RUNNING || code == exit::FAILED {
                    Fail(code, format!("{why} The thread may have started; retry with --request-id {request_id}."))
                } else {
                    Fail(code, why)
                }
            })?;
            p.print(&v, |v| format!("{}\n", v["thread_id"]));
            Ok(exit::OK)
        }
        Command::ThreadSend { thread, .. } => {
            let v = s.call("send_message", json!({"thread_id": thread, "text": text}))?;
            p.print(&v, |_| format!("Sent to thread {thread}.\n"));
            Ok(exit::OK)
        }
        Command::ThreadInterrupt { thread } => {
            let v = s.call("interrupt_thread", json!({"thread_id": thread}))?;
            p.print(&v, |_| format!("Interrupted thread {thread}.\n"));
            Ok(exit::OK)
        }
        Command::ThreadStop { thread } => {
            let v = s.call("stop_thread", json!({"thread_id": thread}))?;
            p.print(&v, |_| format!("Stopped thread {thread}.\n"));
            Ok(exit::OK)
        }
        Command::ThreadShow {
            thread,
            since,
            follow: false,
            ..
        } => {
            let status = s.call("thread_status", json!({"thread_id": thread}))?;
            let read = s.call(
                "read_thread",
                json!({"thread_id": thread, "since_seq": since}),
            )?;
            p.print(&read, |read| output::show(&status, read));
            Ok(exit::OK)
        }
        Command::ThreadShow {
            thread,
            since,
            follow: true,
            timeout_s,
        } => follow(&mut s, p, *thread, *since, deadline(*timeout_s)),
        Command::ThreadWait { thread, timeout_s } => {
            let until = deadline(*timeout_s);
            loop {
                let v = s.call(
                    "wait_thread",
                    json!({"thread_id": thread, "timeout_s": slice(until, WAIT_SLICE_S)}),
                )?;
                let done = v["done"] == true;
                if done || until.is_some_and(|u| Instant::now() >= u) {
                    p.print(&v, output::wait);
                    return Ok(match (done, v["turn"]["is_error"] == true) {
                        (false, _) => exit::TIMED_OUT,
                        (true, true) => exit::FAILED,
                        (true, false) => exit::OK,
                    });
                }
            }
        }
    }
}

/// `show --follow`: each new chunk of text until the turn ends, or `until` passes.
fn follow(
    s: &mut Session,
    p: &mut Printer,
    thread: i64,
    mut since: i64,
    until: Option<Instant>,
) -> Result<i32, Fail> {
    let mut done = false;
    loop {
        let read = s.call(
            "read_thread",
            json!({"thread_id": thread, "since_seq": since}),
        )?;
        let fresh = read["last_seq"].as_i64().unwrap_or(since) > since;
        since = read["last_seq"].as_i64().unwrap_or(since);
        if fresh || p.json {
            p.print(&read, |r| {
                let text = r["text"].as_str().unwrap_or_default();
                if text.is_empty() {
                    String::new()
                } else {
                    format!("{text}\n")
                }
            });
        }
        if done {
            return Ok(exit::OK);
        }
        if until.is_some_and(|u| Instant::now() >= u) {
            return Ok(exit::TIMED_OUT);
        }
        let wait = s.call(
            "wait_thread",
            json!({"thread_id": thread, "timeout_s": slice(until, FOLLOW_SLICE_S)}),
        )?;
        done = wait["done"] == true;
    }
}

fn deadline(timeout_s: Option<u64>) -> Option<Instant> {
    timeout_s.map(|t| Instant::now() + Duration::from_secs(t))
}

/// The next `wait_thread` timeout: at most `max`, at least 1, never past `until`.
fn slice(until: Option<Instant>, max: u64) -> u64 {
    let left = until.map_or(max, |u| {
        u.saturating_duration_since(Instant::now())
            .as_secs_f64()
            .ceil() as u64
    });
    left.clamp(1, max)
}

/// The prompt or message: the argument, or stdin for `-` (bounded, UTF-8), never empty or over [`MAX_TEXT`].
fn read_text(text: &Text, stdin: &mut dyn Read) -> Result<String, Fail> {
    let text = match text {
        Text::Arg(t) => t.clone(),
        Text::Stdin => {
            let mut bytes = Vec::new();
            stdin
                .take(4 * MAX_TEXT as u64 + 4)
                .read_to_end(&mut bytes)
                .map_err(|e| Fail(exit::FAILED, format!("reading stdin: {e}")))?;
            let mut t =
                String::from_utf8(bytes).map_err(|_| Fail::usage("stdin isn't UTF-8 text"))?;
            // A trailing newline (from echo or a file) isn't part of the prompt.
            if t.ends_with('\n') {
                t.pop();
                if t.ends_with('\r') {
                    t.pop();
                }
            }
            t
        }
    };
    if text.trim().is_empty() {
        return Err(Fail::usage("the text is empty"));
    }
    if text.chars().count() > MAX_TEXT {
        return Err(Fail::usage(format!(
            "the text is over {MAX_TEXT} characters"
        )));
    }
    Ok(text)
}

/// One connection to SkyeLab, initialized as the client `skyelab-cli`.
struct Session {
    reader: BufReader<Conn>,
    writer: Conn,
    next: i64,
    dirs: Dirs,
    id: String,
}

fn refused(r: &Refusal) -> Fail {
    let code = match r {
        Refusal::NotRunning => exit::NOT_RUNNING,
        Refusal::Gone | Refusal::NoToken => exit::NOT_CONNECTED,
        Refusal::Busy | Refusal::Impostor | Refusal::Nonce(_) => exit::FAILED,
    };
    Fail(code, r.message())
}

impl Session {
    fn open(dirs: &Dirs, account: Option<&str>, cwd: &Path) -> Result<Session, Fail> {
        let settings =
            AppSettings::load(&dirs.settings).map_err(|e| Fail(exit::FAILED, format!("{e:#}")))?;
        let folder_account = match account {
            Some(_) => None,
            None => AccountsConfig::load(&dirs.accounts)
                .map_err(|e| Fail(exit::FAILED, format!("{e:#}")))?
                .resolve(cwd)
                .map(|a| a.id.clone()),
        };
        let client = clients::cli_client(&settings.outside, account, folder_account.as_deref())
            .map_err(|why| {
                // Only a guess between accounts is a usage error; anything else is a missing connection.
                let code =
                    if account.is_none() && folder_account.is_none() && why.contains("--account") {
                        exit::USAGE
                    } else {
                        exit::NOT_CONNECTED
                    };
                Fail(code, why)
            })?;
        let conn = bridge::connect(&clients::runs_root(&dirs.data), &dirs.data, &client.id)
            .map_err(|r| refused(&r))?;
        let writer = conn
            .try_clone()
            .map_err(|e| Fail(exit::FAILED, format!("connecting to SkyeLab: {e}")))?;
        let mut s = Session {
            reader: BufReader::new(conn),
            writer,
            next: 0,
            dirs: dirs.clone(),
            id: client.id.clone(),
        };
        s.request(
            "initialize",
            json!({"protocolVersion": super::server::PROTOCOL_VERSIONS[0], "capabilities": {},
                   "clientInfo": {"name": "skyelab-cli", "version": env!("CARGO_PKG_VERSION")}}),
        )?;
        Ok(s)
    }

    /// One JSON-RPC request and its answer. A connection that ends first is probed with a fresh handshake (never the
    /// request again) to say why: SkyeLab quit, or this connection was revoked.
    fn request(&mut self, method: &str, params: Value) -> Result<Value, Fail> {
        self.next += 1;
        let msg = json!({"jsonrpc": "2.0", "id": self.next, "method": method, "params": params});
        if writeln!(self.writer, "{msg}")
            .and_then(|()| self.writer.flush())
            .is_err()
        {
            return Err(self.closed());
        }
        let mut line = Vec::new();
        let n = self
            .reader
            .by_ref()
            .take(MAX_LINE + 1)
            .read_until(b'\n', &mut line)
            .map_err(|_| self.closed())?;
        if n == 0 || !line.ends_with(b"\n") {
            return Err(if n as u64 > MAX_LINE {
                Fail(
                    exit::FAILED,
                    format!("SkyeLab sent an answer over {MAX_LINE} bytes"),
                )
            } else {
                self.closed()
            });
        }
        let answer: Value = serde_json::from_slice(&line).map_err(|_| {
            Fail(
                exit::FAILED,
                "SkyeLab sent an answer that isn't JSON".into(),
            )
        })?;
        if let Some(e) = answer.get("error") {
            return Err(Fail(
                exit::FAILED,
                e["message"]
                    .as_str()
                    .unwrap_or("SkyeLab refused the request")
                    .to_owned(),
            ));
        }
        Ok(answer["result"].clone())
    }

    /// A tool's JSON answer, or its error mapped to an exit code.
    fn call(&mut self, tool: &str, arguments: Value) -> Result<Value, Fail> {
        let result = self.request("tools/call", json!({"name": tool, "arguments": arguments}))?;
        let text = result["content"][0]["text"].as_str().unwrap_or_default();
        if result["isError"] != false {
            return Err(Fail(classify(text), text.to_owned()));
        }
        serde_json::from_str(text).map_err(|_| {
            Fail(
                exit::FAILED,
                format!("{tool} answered with something that isn't JSON"),
            )
        })
    }

    /// Why the connection ended.
    fn closed(&self) -> Fail {
        match bridge::connect(
            &clients::runs_root(&self.dirs.data),
            &self.dirs.data,
            &self.id,
        ) {
            Ok(_) => Fail(
                exit::FAILED,
                "SkyeLab closed the connection; try again.".into(),
            ),
            Err(r) => refused(&r),
        }
    }

    /// The project whose folder holds `dir`: the deepest, comparing canonical paths by whole components.
    fn project_at(&mut self, dir: &Path) -> Result<i64, Fail> {
        let dir = std::fs::canonicalize(dir).map_err(|e| {
            Fail::usage(format!(
                "{} can't be opened ({e}); pass --project",
                dir.display()
            ))
        })?;
        let projects = self.call("list_projects", json!({}))?;
        projects
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| {
                let root = std::fs::canonicalize(p["path"].as_str()?).ok()?;
                Some((p["id"].as_i64()?, root))
            })
            .filter(|(_, root)| dir.starts_with(root))
            .max_by_key(|(_, root)| root.components().count())
            .map(|(id, _)| id)
            .ok_or_else(|| {
                Fail(
                    exit::REFUSED,
                    format!(
                        "{} isn't in a project this connection's account can use (it is unbound, another account's, or \
                         not added to SkyeLab); pass --project <id> (skyelab project list)",
                        dir.display()
                    ),
                )
            })
    }
}
