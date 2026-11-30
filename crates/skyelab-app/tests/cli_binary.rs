//! Criteria 3–10, 15, 16: the real `skyelab` binary as a CLI, against the real outside-MCP `Server` (a unix socket, or
//! the named pipe on Windows) whose host is a test double. The real app's account rules are criterion 11's test
//! (`workspace/outside_cli_test.rs`). Runs on every OS: no `cfg(unix)` here.

use serde_json::{Value, json};
use skyelab_agent::mcp::{Host, OutsideState, Server, Tool};
use skyelab_core::AppSettings;
use skyelab_core::outside_clients::{self as clients, Kind};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const UNBOUND: &str = "that project's folder isn't bound to an account; SkyeLab never picks one, so nothing was started";
const NOT_YOURS: &str = "thread 99 doesn't exist or wasn't started by this app";
const NASTY: &str = "t\x1b]52;c;ZWNobyBoaQ==\x07i\x1b[2Kt\rl\u{9b}31me\x7f\u{202e}x";

struct Fake {
    id: String,
    hash: String,
    state: Mutex<OutsideState>,
    projects: Vec<(i64, PathBuf)>,
    title: Mutex<String>,
    hellos: Mutex<Vec<Value>>,
    calls: Mutex<Vec<(String, Value)>>,
    follow_waits: Mutex<u32>,
}

impl Fake {
    fn calls(&self) -> Vec<(String, Value)> {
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

struct Rig {
    root: tempfile::TempDir,
    host: Arc<Fake>,
    server: Option<Server>,
    token: String,
    /// The project folders: 1 outer, 2 nested in it.
    outer: PathBuf,
    inner: PathBuf,
}

/// A rig whose CLI client for `work` is in `state`; `running` starts the server.
fn rig(state: OutsideState, running: bool) -> Rig {
    let root = tempfile::tempdir().expect("tempdir");
    let base = std::fs::canonicalize(root.path()).expect("canonical");
    let data = base.join("data");
    let outer = base.join("proj");
    let inner = outer.join("inner");
    std::fs::create_dir_all(inner.join("deeper")).expect("projects");
    std::fs::create_dir_all(base.join("projc")).expect("sibling");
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
    fn base(&self) -> PathBuf {
        std::fs::canonicalize(self.root.path()).expect("canonical")
    }

    fn command(&self, args: &[&str], cwd: &Path) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_skyelab"));
        cmd.args(args)
            .env("SKYELAB_CLI_DIRS", self.base())
            .current_dir(cwd);
        cmd
    }

    fn run_in(&self, args: &[&str], cwd: &Path, stdin: Option<&str>) -> Output {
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

    fn run(&self, args: &[&str]) -> Output {
        self.run_in(args, &self.base(), None)
    }

    /// Revokes the way the app does: out of settings.toml, token deleted, connections cut.
    fn revoke(&self) {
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

fn code(out: &Output) -> i32 {
    out.status.code().expect("exited, not killed")
}

fn stdout(out: &Output) -> String {
    String::from_utf8(out.stdout.clone()).expect("utf-8")
}

fn stderr(out: &Output) -> String {
    String::from_utf8(out.stderr.clone()).expect("utf-8")
}

#[test]
fn not_running_and_not_connected_have_their_own_codes() {
    let r = rig(OutsideState::Allowed, false);
    let out = r.run(&["project", "list", "--account", "work"]);
    assert_eq!(code(&out), 5, "{}", stderr(&out));
    assert!(stderr(&out).contains("isn't running"), "{}", stderr(&out));

    let out = r.run(&["project", "list", "--account", "nope"]);
    assert_eq!(code(&out), 4, "{}", stderr(&out));
    assert!(
        stderr(&out).contains("Settings → Connected apps"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn an_unapproved_client_waits_and_raises_the_prompt() {
    let r = rig(OutsideState::Waiting, true);
    let out = r.run(&["project", "list", "--account", "work"]);
    assert_eq!(code(&out), 3, "{}", stderr(&out));
    assert!(stderr(&out).contains("approval"), "{}", stderr(&out));
    let hellos = r.host.hellos.lock().expect("lock").clone();
    assert!(
        hellos.iter().any(|h| h["name"] == "skyelab-cli"),
        "{hellos:?}"
    );
    assert!(r.host.calls().is_empty(), "nothing ran before approval");
}

#[test]
fn approved_lists_read_as_text_and_as_stable_json() {
    let r = rig(OutsideState::Allowed, true);
    let out = r.run(&["project", "list"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let text = stdout(&out);
    assert!(
        text.contains("p1") && text.contains(r.outer.to_str().expect("utf-8")),
        "{text}"
    );

    let out = r.run(&["project", "list", "--json"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let want = format!(
        "[{{\"id\":1,\"name\":\"p1\",\"path\":{}}},{{\"id\":2,\"name\":\"p2\",\"path\":{}}}]\n",
        json!(r.outer),
        json!(r.inner)
    );
    assert_eq!(stdout(&out), want);

    let out = r.run(&["thread", "list", "--account", "work"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let text = stdout(&out);
    assert!(
        text.contains('8') && text.contains("idle") && text.contains("the docs"),
        "{text}"
    );

    let out = r.run(&["--json", "thread", "list"]);
    assert_eq!(
        stdout(&out),
        "{\"threads\":[{\"project_id\":1,\"status\":\"idle\",\"thread_id\":8,\"title\":\"the docs\",\"updated_at\":5}]}\n"
    );
}

#[test]
fn start_takes_the_prompt_from_the_argument_or_stdin_and_the_deepest_project() {
    let r = rig(OutsideState::Allowed, true);
    let out = r.run(&["thread", "start", "--project", "1", "write the docs"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(stdout(&out), "42\n");

    let out = r.run_in(
        &["thread", "start", "--json", "--project", "1", "-"],
        &r.base(),
        Some("from stdin\n"),
    );
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(stdout(&out), "{\"thread_id\":42}\n");

    let out = r.run_in(
        &["thread", "start", "nested"],
        &r.inner.join("deeper"),
        None,
    );
    assert_eq!(code(&out), 0, "{}", stderr(&out));

    let starts: Vec<Value> = r
        .host
        .calls()
        .into_iter()
        .filter(|(n, _)| n == "start_thread")
        .map(|(_, v)| v)
        .collect();
    assert_eq!(starts.len(), 3, "{starts:?}");
    assert_eq!(
        (
            starts[0]["project_id"].as_i64(),
            starts[0]["prompt"].as_str()
        ),
        (Some(1), Some("write the docs"))
    );
    assert_eq!(
        starts[1]["prompt"].as_str().map(str::trim_end),
        Some("from stdin")
    );
    assert_eq!(
        starts[2]["project_id"].as_i64(),
        Some(2),
        "the deepest project holding the folder"
    );
    for s in &starts {
        assert!(
            s["request_id"].as_str().is_some_and(|id| !id.is_empty()),
            "{s}"
        );
    }

    // A sibling whose name only starts with the project's: no project, nothing started.
    let before = r.host.calls().len();
    let out = r.run_in(&["thread", "start", "x"], &r.base().join("projc"), None);
    assert_eq!(code(&out), 6, "{}", stderr(&out));
    assert!(stderr(&out).contains("--project"), "{}", stderr(&out));
    assert!(
        r.host.calls()[before..]
            .iter()
            .all(|(n, _)| n != "start_thread")
    );
}

#[test]
fn a_refused_start_exits_6_with_the_reason() {
    let r = rig(OutsideState::Allowed, true);
    let out = r.run(&["thread", "start", "--project", "3", "x"]);
    assert_eq!(code(&out), 6, "{}", stderr(&out));
    assert!(stderr(&out).contains("never picks"), "{}", stderr(&out));
}

#[test]
fn send_interrupt_and_stop_reach_their_tools() {
    let r = rig(OutsideState::Allowed, true);
    for (args, stdin) in [
        (vec!["thread", "send", "8", "more"], None),
        (vec!["thread", "send", "8", "-"], Some("piped")),
        (vec!["thread", "interrupt", "8"], None),
        (vec!["thread", "stop", "8"], None),
    ] {
        let out = r.run_in(&args, &r.base(), stdin);
        assert_eq!(code(&out), 0, "{args:?}: {}", stderr(&out));
    }
    let calls = r.host.calls();
    assert_eq!(
        calls,
        vec![
            (
                "send_message".into(),
                json!({"thread_id": 8, "text": "more"})
            ),
            (
                "send_message".into(),
                json!({"thread_id": 8, "text": "piped"})
            ),
            ("interrupt_thread".into(), json!({"thread_id": 8})),
            ("stop_thread".into(), json!({"thread_id": 8})),
        ]
    );
    let out = r.run(&["thread", "send", "99", "x"]);
    assert_eq!(code(&out), 6, "{}", stderr(&out));
}

#[test]
fn wait_exits_by_how_the_turn_ended() {
    let r = rig(OutsideState::Allowed, true);
    let started = Instant::now();
    let out = r.run(&["thread", "wait", "7", "--timeout", "1"]);
    assert_eq!(code(&out), 7, "{}", stderr(&out));
    assert!(started.elapsed() < Duration::from_secs(10));

    let out = r.run(&["thread", "wait", "8"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(stdout(&out).contains("all good"), "{}", stdout(&out));

    let out = r.run(&["thread", "wait", "9"]);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(stdout(&out).contains("it broke") || stderr(&out).contains("it broke"));
}

#[test]
fn show_follow_streams_until_done_or_timeout() {
    let r = rig(OutsideState::Allowed, true);
    let out = r.run(&["thread", "show", "10", "--follow"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let text = stdout(&out);
    let (a, b) = (text.find("first chunk"), text.find("second chunk"));
    assert!(a.is_some() && b.is_some() && a < b, "{text}");

    *r.host.follow_waits.lock().expect("lock") = 0;
    let out = r.run(&["thread", "show", "10", "--follow", "--json"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let lines: Vec<Value> = stdout(&out)
        .lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{l}: {e}")))
        .collect();
    assert!(
        lines.iter().any(|l| l["text"] == "first chunk"),
        "{lines:?}"
    );
    assert!(
        lines.iter().any(|l| l["text"] == "second chunk"),
        "{lines:?}"
    );

    let started = Instant::now();
    let out = r.run(&["thread", "show", "7", "--follow", "--timeout", "1"]);
    assert_eq!(code(&out), 7, "{}", stderr(&out));
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn a_revoked_client_is_refused_live_and_on_its_next_run() {
    let r = rig(OutsideState::Allowed, true);
    let mut waiting = skyelab_core::process::Captured::spawn(
        &mut r.command(&["thread", "wait", "7", "--timeout", "60"], &r.base()),
        None,
    )
    .expect("spawn");
    let deadline = Instant::now() + Duration::from_secs(30);
    while !r.host.calls().iter().any(|(n, _)| n == "wait_thread") {
        assert!(Instant::now() < deadline, "the wait never reached the app");
        std::thread::sleep(Duration::from_millis(50));
    }
    r.revoke();
    let deadline = Instant::now() + Duration::from_secs(30);
    let status = loop {
        if let Some(status) = waiting.child.try_wait().expect("wait") {
            break status;
        }
        assert!(Instant::now() < deadline, "the wait didn't end on revoke");
        std::thread::sleep(Duration::from_millis(50));
    };
    let out = waiting.output(status).expect("output");
    assert_eq!(code(&out), 4, "{}", stderr(&out));
    assert!(!stderr(&out).contains(&r.token));

    let out = r.run(&["thread", "list", "--account", "work"]);
    assert_eq!(code(&out), 4, "{}", stderr(&out));
    assert!(stderr(&out).contains("revoked"), "{}", stderr(&out));
}

#[test]
fn thread_text_and_errors_cannot_drive_the_terminal() {
    let r = rig(OutsideState::Allowed, true);
    *r.host.title.lock().expect("lock") = NASTY.into();
    for args in [vec!["thread", "list"], vec!["thread", "list", "--json"]] {
        let out = r.run(&args);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        let text = stdout(&out);
        for bad in ['\x1b', '\x07', '\u{9b}', '\x7f', '\u{202e}'] {
            assert!(!text.contains(bad), "{args:?}: {bad:?} in {text:?}");
        }
    }
    let out = r.run(&["thread", "list"]);
    assert!(!stdout(&out).contains('\r'));
    let out = r.run(&["thread", "start", "--project", "5", "x"]);
    assert_eq!(code(&out), 6, "{}", stderr(&out));
    let err = stderr(&out);
    for bad in ['\x1b', '\x07', '\r', '\u{9b}', '\x7f', '\u{202e}'] {
        assert!(!err.contains(bad), "{bad:?} in {err:?}");
    }
}
