//! `skyelab project …` / `skyelab thread …`: an outside client of kind `Kind::Cli` (docs/orchestration.md, Outside
//! apps). It never logs what it sends or gets.

mod args;
mod output;
mod session;

pub use args::{Cli, Command, Project, Text, help, parse};
pub use output::clean;

use super::outside::{GONE, REVOKED, WAITING};
use serde_json::{Value, json};
use session::Session;
use skyelab_core::AccountsConfig;
use skyelab_core::AppSettings;
use skyelab_core::outside_clients as clients;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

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

use super::tools::MAX_TEXT;
const WAIT_SLICE_S: u64 = super::outside::MAX_WAIT_S;
const FOLLOW_SLICE_S: u64 = 2;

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

/// The exit code for a tool's error text: only SkyeLab's own texts, exactly, are 3 and 4.
pub fn classify(error: &str) -> i32 {
    match error {
        WAITING => exit::WAITING,
        GONE | REVOKED => exit::NOT_CONNECTED,
        _ => exit::REFUSED,
    }
}

/// Whether `args` (after the program name) are a CLI command: the first word past the CLI's flags is `thread`,
/// `project`, `help` or `version`, or `-h` / `--help` / `-V` / `--version` comes before any `--` (help and the version
/// never reach the app, whatever else the line holds: the parser answers a stray word with a usage error).
pub fn is_cli(args: &[std::ffi::OsString]) -> bool {
    let asks_help = args
        .iter()
        .take_while(|a| *a != "--")
        .any(|a| a == "-h" || a == "--help" || a == "-V" || a == "--version");
    if asks_help {
        return true;
    }
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.to_str() {
            Some(f) if args::SWITCHES.contains(&f) => {}
            Some(f) if args::VALUE_FLAGS.contains(&f) => {
                it.next();
            }
            Some(w) => return matches!(w, "thread" | "project" | "help" | "version"),
            None => return false,
        }
    }
    false
}

/// `skyelab thread …` from the real process: its args, folder and stdio.
pub fn main() -> i32 {
    let (mut out, mut err) = (std::io::stdout().lock(), std::io::stderr().lock());
    // Never a lossy copy: a path that isn't UTF-8 could alias another folder.
    let Ok(args) = std::env::args_os()
        .skip(1)
        .map(std::ffi::OsString::into_string)
        .collect::<Result<Vec<String>, _>>()
    else {
        let _ = writeln!(err, "skyelab: every argument must be UTF-8 text");
        return exit::USAGE;
    };
    // Before the data dir: the version needs no SkyeLab, not even a HOME.
    if matches!(
        parse(&args),
        Ok(Cli {
            command: Command::Version,
            ..
        })
    ) {
        let _ = writeln!(out, "{}", version());
        return exit::OK;
    }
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

fn version() -> String {
    format!("skyelab {}", env!("CARGO_PKG_VERSION"))
}

pub(super) struct Fail(i32, String);

impl Fail {
    pub(super) fn usage(why: impl Into<String>) -> Fail {
        Fail(exit::USAGE, why.into())
    }
}

/// Runs one command line. Output that can't be written (a closed pipe, a full disk) ends it with exit 1.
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
            let usage = help(&[]).unwrap_or_default();
            let _ = writeln!(err, "skyelab: {}\n\n{usage}", clean(&why, false));
            return exit::USAGE;
        }
    };
    if cli.command == Command::Version {
        let _ = writeln!(out, "{}", version());
        return exit::OK;
    }
    if let Command::Help(words) = &cli.command {
        // parse checked the words.
        let _ = writeln!(out, "{}", help(words).unwrap_or_default());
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
    fn print(&mut self, value: &Value, human: impl FnOnce(&Value) -> String) -> Result<(), Fail> {
        let text = if self.json {
            format!("{}\n", sorted(value))
        } else {
            human(value)
        };
        self.out
            .write_all(clean(&text, self.json).as_bytes())
            .and_then(|()| self.out.flush())
            .map_err(|e| Fail(exit::FAILED, format!("writing the output: {e}")))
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
        Command::Help(_) | Command::Version => Ok(exit::OK),
        Command::ProjectList => {
            let v = s.call("list_projects", json!({}))?;
            p.print(&v, output::projects)?;
            Ok(exit::OK)
        }
        Command::ThreadList { project } => {
            let v = s.call("list_threads", json!({"project_id": project}))?;
            p.print(&v, output::threads)?;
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
            p.print(&v, |v| format!("{}\n", v["thread_id"]))?;
            Ok(exit::OK)
        }
        Command::ThreadSend { thread, .. } => {
            let v = s.call("send_message", json!({"thread_id": thread, "text": text}))?;
            p.print(&v, |_| format!("Sent to thread {thread}.\n"))?;
            Ok(exit::OK)
        }
        Command::ThreadInterrupt { thread } => {
            let v = s.call("interrupt_thread", json!({"thread_id": thread}))?;
            p.print(&v, |_| format!("Interrupted thread {thread}.\n"))?;
            Ok(exit::OK)
        }
        Command::ThreadStop { thread } => {
            let v = s.call("stop_thread", json!({"thread_id": thread}))?;
            p.print(&v, |_| format!("Stopped thread {thread}.\n"))?;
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
            p.print(&read, |read| output::show(&status, read))?;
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
                    p.print(&v, output::wait)?;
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

fn follow(
    s: &mut Session,
    p: &mut Printer,
    thread: i64,
    mut since: i64,
    until: Option<Instant>,
) -> Result<i32, Fail> {
    let mut done: Option<Value> = None;
    loop {
        let read = s.call(
            "read_thread",
            json!({"thread_id": thread, "since_seq": since}),
        )?;
        let fresh = read["last_seq"].as_i64().unwrap_or(since) > since;
        since = read["last_seq"].as_i64().unwrap_or(since);
        if fresh {
            p.print(&read, |r| match r["text"].as_str().unwrap_or_default() {
                "" => String::new(),
                text => format!("{text}\n"),
            })?;
        }
        if let Some(wait) = done {
            return Ok(if wait["turn"]["is_error"] == true {
                exit::FAILED
            } else {
                exit::OK
            });
        }
        if until.is_some_and(|u| Instant::now() >= u) {
            return Ok(exit::TIMED_OUT);
        }
        let wait = s.call(
            "wait_thread",
            json!({"thread_id": thread, "timeout_s": slice(until, FOLLOW_SLICE_S)}),
        )?;
        done = (wait["done"] == true).then_some(wait);
    }
}

fn deadline(timeout_s: Option<u64>) -> Option<Instant> {
    timeout_s.map(|t| Instant::now() + Duration::from_secs(t))
}

/// The next `wait_thread` timeout: what is left before `until`, rounded up, from 1 to `max`.
fn slice(until: Option<Instant>, max: u64) -> u64 {
    let left = until.map_or(max, |u| {
        u.saturating_duration_since(Instant::now())
            .as_secs_f64()
            .ceil() as u64
    });
    left.clamp(1, max)
}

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
