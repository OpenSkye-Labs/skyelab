//! The binary CLI test's rig: a test-double host behind the real outside-MCP `Server`, a CLI client made as the
//! Connect dialog makes it, and helpers to run the built `skyelab` binary against them.

use serde_json::{Value, json};
use skyelab_agent::mcp::{Host, OutsideState, Server, Tool};
use skyelab_core::AppSettings;
use skyelab_core::outside_clients::{self as clients, Kind};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const UNBOUND: &str = "that project's folder isn't bound to an account; SkyeLab never picks one, so nothing was started";
pub const NOT_YOURS: &str = "thread 99 doesn't exist or wasn't started by this app";
pub const NASTY: &str = "t\x1b]52;c;ZWNobyBoaQ==\x07i\x1b[2Kt\rl\u{9b}31me\x7f\u{202e}x";

pub struct Fake {
    pub id: String,
    pub hash: String,
    pub state: Mutex<OutsideState>,
    pub projects: Vec<(i64, PathBuf)>,
    pub title: Mutex<String>,
    pub hellos: Mutex<Vec<Value>>,
    pub calls: Mutex<Vec<(String, Value)>>,
    pub follow_waits: Mutex<u32>,
}

impl Fake {
    pub fn calls(&self) -> Vec<(String, Value)> {
        self.calls.lock().expect("lock").clone()
    }
}

fn record(tool: &Tool) -> (String, Value) {
    match tool {
        Tool::ListProjects => ("list_projects".into(), json!({})),
        Tool::ListThreads { project_id } => {
            ("list_threads".into(), json!({"project_id": project_id}))
        }
        Tool::StartThread {
            project_id,
            prompt,
            worktree,
            request_id,
        } => (
            "start_thread".into(),
            json!({"project_id": project_id, "prompt": prompt, "worktree": worktree, "request_id": request_id}),
        ),
        Tool::ThreadStatus { thread_id } => {
            ("thread_status".into(), json!({"thread_id": thread_id}))
        }
        Tool::ReadThread {
            thread_id,
            since_seq,
        } => (
            "read_thread".into(),
            json!({"thread_id": thread_id, "since_seq": since_seq}),
        ),
        Tool::SendMessage { thread_id, text } => (
            "send_message".into(),
            json!({"thread_id": thread_id, "text": text}),
        ),
        Tool::WaitThread {
            thread_id,
            timeout_s,
        } => (
            "wait_thread".into(),
            json!({"thread_id": thread_id, "timeout_s": timeout_s}),
        ),
        Tool::InterruptThread { thread_id } => {
            ("interrupt_thread".into(), json!({"thread_id": thread_id}))
        }
        Tool::StopThread { thread_id } => ("stop_thread".into(), json!({"thread_id": thread_id})),
        other => (format!("{other:?}"), Value::Null),
    }
}

impl Host for Fake {
    fn call(&self, _: &skyelab_agent::mcp::Caller, _: Tool) -> Result<Value, String> {
        Err("no in-app threads here".into())
    }

    fn outside_hash(&self, id: &str) -> Option<String> {
        (id == self.id && *self.state.lock().expect("lock") != OutsideState::Gone)
            .then(|| self.hash.clone())
    }

    fn outside_state(&self, id: &str) -> OutsideState {
        if id == self.id {
            *self.state.lock().expect("lock")
        } else {
            OutsideState::Gone
        }
    }

    fn outside_hello(&self, _: &str, info: &Value) {
        self.hellos.lock().expect("lock").push(info.clone());
    }

    fn call_outside(
        &self,
        _: &str,
        tool: Tool,
        granted: &dyn Fn() -> bool,
    ) -> Result<Value, String> {
        self.calls.lock().expect("lock").push(record(&tool));
        match tool {
            Tool::ListProjects => Ok(Value::Array(
                self.projects
                    .iter()
                    .map(|(id, p)| json!({"id": id, "name": format!("p{id}"), "path": p}))
                    .collect(),
            )),
            Tool::ListThreads { .. } => Ok(
                json!({"threads": [{"thread_id": 8, "title": *self.title.lock().expect("lock"),
                "status": "idle", "project_id": 1, "updated_at": 5}]}),
            ),
            Tool::StartThread { project_id: 3, .. } => Err(UNBOUND.into()),
            Tool::StartThread { project_id: 5, .. } => Err(NASTY.into()),
            Tool::StartThread { .. } => Ok(json!({"thread_id": 42})),
            Tool::SendMessage { thread_id: 99, .. } => Err(NOT_YOURS.into()),
            Tool::SendMessage { .. } | Tool::InterruptThread { .. } | Tool::StopThread { .. } => {
                Ok(json!({"ok": true}))
            }
            Tool::ThreadStatus { thread_id } => {
                Ok(json!({"thread_id": thread_id, "title": "the docs",
                "status": "working", "account_id": "work", "project_id": 1}))
            }
            Tool::ReadThread {
                thread_id: 10,
                since_seq,
            } => {
                let (last, text) = match since_seq {
                    0 => (1, "first chunk"),
                    1 => (2, "second chunk"),
                    _ => (2, ""),
                };
                Ok(
                    json!({"thread_id": 10, "status": "working", "last_seq": last, "text": text, "result": null}),
                )
            }
            Tool::ReadThread {
                thread_id,
                since_seq,
            } => Ok(json!({"thread_id": thread_id, "status": "working",
                "last_seq": since_seq, "text": "", "result": null})),
            Tool::WaitThread { thread_id: 8, .. } => {
                Ok(json!({"thread_id": 8, "status": "idle", "done": true,
                "turn": {"is_error": false, "summary": "all good", "duration_ms": 5, "cost_usd": null, "files_changed": []}}))
            }
            Tool::WaitThread { thread_id: 9, .. } => {
                Ok(json!({"thread_id": 9, "status": "idle", "done": true,
                "turn": {"is_error": true, "summary": "it broke", "duration_ms": 5, "cost_usd": null, "files_changed": []}}))
            }
            Tool::WaitThread { thread_id: 10, .. } => {
                let mut n = self.follow_waits.lock().expect("lock");
                *n += 1;
                Ok(
                    json!({"thread_id": 10, "status": if *n >= 2 {"idle"} else {"working"}, "done": *n >= 2}),
                )
            }
            Tool::WaitThread {
                thread_id,
                timeout_s,
            } => {
                let end = Instant::now() + Duration::from_secs(timeout_s);
                while Instant::now() < end {
                    if !granted() {
                        return Err(skyelab_agent::mcp::outside::REVOKED.into());
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                Ok(json!({"thread_id": thread_id, "status": "working", "done": false}))
            }
            other => Err(format!("unexpected {other:?}")),
        }
    }
}

pub struct Rig {
    pub root: tempfile::TempDir,
    pub host: Arc<Fake>,
    pub server: Option<Server>,
    pub token: String,
    /// The project folders: 1 outer, 2 nested in it.
    pub outer: PathBuf,
    pub inner: PathBuf,
}

/// A rig whose CLI client for `work` is in `state`; `running` starts the server.
pub fn rig(state: OutsideState, running: bool) -> Rig {
    let root = tempfile::tempdir().expect("tempdir");
    let base = std::fs::canonicalize(root.path()).expect("canonical");
    let data = base.join("data");
    let outer = base.join("proj");
    let inner = outer.join("inner");
    std::fs::create_dir_all(inner.join("deeper")).expect("projects");
    std::fs::create_dir_all(base.join("projc")).expect("sibling");
    std::fs::create_dir_all(outer.join("other")).expect("another account's folder");
    // A Rust-escaped string is a valid TOML basic string for these paths (backslashes doubled on Windows).
    let toml_path = |p: &Path| format!("{:?}", p.to_string_lossy());
    std::fs::write(
        base.join("accounts.toml"),
        format!(
            "[[account]]\nid = \"work\"\nlabel = \"Work\"\nconfig_dir = {work}\n\n\
             [[account]]\nid = \"me\"\nlabel = \"Me\"\nconfig_dir = {me}\n\n\
             [[binding]]\npath = {b}\naccount = \"work\"\nresolved = {b}\n\n\
             [[binding]]\npath = {o}\naccount = \"me\"\nresolved = {o}\n",
            work = toml_path(&base.join(".claude-work")),
            me = toml_path(&base.join(".claude-me")),
            b = toml_path(&base),
            o = toml_path(&outer.join("other")),
        ),
    )
    .expect("accounts");
    let client =
        clients::make(&data, "Terminal (skyelab CLI)", Kind::Cli, "work", 1).expect("client");
    let token = clients::read_token(&clients::token_path(&data, &client.id)).expect("token");
    let mut settings = AppSettings::default();
    settings.outside.clients.push(client.clone());
    settings
        .save(&base.join("settings.toml"))
        .expect("settings");
    let host = Arc::new(Fake {
        id: client.id,
        hash: client.token_hash,
        state: Mutex::new(state),
        projects: vec![(1, outer.clone()), (2, inner.clone())],
        title: Mutex::new("the docs".into()),
        hellos: Mutex::default(),
        calls: Mutex::default(),
        follow_waits: Mutex::default(),
    });
    let server = running.then(|| {
        let run = clients::runs_root(&data).join(std::process::id().to_string());
        Server::start(&run, host.clone()).expect("server")
    });
    Rig {
        root,
        host,
        server,
        token,
        outer,
        inner,
    }
}

impl Rig {
    pub fn base(&self) -> PathBuf {
        std::fs::canonicalize(self.root.path()).expect("canonical")
    }

    pub fn command(&self, args: &[&str], cwd: &Path) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_skyelab"));
        cmd.args(args)
            .env("SKYELAB_CLI_DIRS", self.base())
            .current_dir(cwd);
        cmd
    }

    pub fn run_in(&self, args: &[&str], cwd: &Path, stdin: Option<&str>) -> Output {
        let out = skyelab_core::process::output_within(
            &mut self.command(args, cwd),
            stdin.map(str::as_bytes),
            Duration::from_secs(60),
        )
        .expect("the CLI ran");
        for s in [&out.stdout, &out.stderr] {
            assert!(
                !String::from_utf8_lossy(s).contains(&self.token),
                "the token was printed"
            );
        }
        out
    }

    pub fn run(&self, args: &[&str]) -> Output {
        self.run_in(args, &self.base(), None)
    }

    /// Revokes the way the app does: out of settings.toml, token deleted, connections cut.
    pub fn revoke(&self) {
        let base = self.base();
        AppSettings::update(&base.join("settings.toml"), |s| {
            s.outside.remove(&self.host.id)
        })
        .expect("update");
        clients::remove_token(&base.join("data"), &self.host.id);
        *self.host.state.lock().expect("lock") = OutsideState::Gone;
        if let Some(server) = &self.server {
            server.cut_outside(&self.host.id);
        }
    }
}

pub fn code(out: &Output) -> i32 {
    out.status.code().expect("exited, not killed")
}

pub fn stdout(out: &Output) -> String {
    String::from_utf8(out.stdout.clone()).expect("utf-8")
}

pub fn stderr(out: &Output) -> String {
    String::from_utf8(out.stderr.clone()).expect("utf-8")
}
