//! The outside-MCP tests' rig: a real workspace with orchestration installed (the real socket), the fake claude,
//! clients made the way the Connect dialog makes them, and the real `skyelab mcp` bridge run in-process over a
//! socket pair, speaking MCP lines as Claude Code or Codex would.
#![cfg(unix)]

use super::delegation_test::{Rig, rig};
use super::orchestrate;
use super::*;
use gpui::{TestAppContext, VisualTestContext};
use serde_json::{Value, json};
use skyelab_agent::mcp::Proxy;
use std::io::{BufRead as _, BufReader, Write as _};
use std::os::unix::net::UnixStream;

pub(super) use crate::test_wait::wait_until;

pub(super) struct Outside {
    pub rig: Rig,
    pub ws: Entity<Workspace>,
    /// settings.toml, where `[outside] clients` live.
    pub settings: PathBuf,
    /// The data dir: token files under `outside/`.
    pub data: PathBuf,
    /// `<data>/run`: the server's run dirs, where the bridge looks for the app.
    pub runs: PathBuf,
}

/// A workspace whose new threads run `bin` (a fixture under tests/fixtures).
pub(super) fn open<'a>(
    bin: &str,
    cx: &'a mut TestAppContext,
) -> (Outside, &'a mut VisualTestContext) {
    cx.executor().allow_parking();
    let (rig, accounts, config) = rig();
    let home = rig._home.path().to_path_buf();
    let data = home.join("data");
    let runs = data.join("run");
    let settings = home.join("settings.toml");
    let proxy = Proxy {
        program: std::env::current_exe().expect("test binary"),
        args: vec![
            "workspace::delegation_test::mcp_proxy_child".into(),
            "--exact".into(),
            "--nocapture".into(),
        ],
    };
    let (store, cfg) = (rig.store.clone(), config.clone());
    let (settings_at, data_at) = (settings.clone(), data.clone());
    // The bridge runs in this process and skips its own pid, so the run dir takes a live pid that isn't ours.
    let run = runs.join(std::os::unix::process::parent_id().to_string());
    let calls = cx.update(|cx| {
        gpui_component::init(cx);
        crate::settings::init(cx);
        skyelab_terminal::init(cx);
        init(cx);
        // Where outside clients are kept: the app's settings.toml and its data dir.
        super::outside_mcp::set_paths(&settings_at, &data_at, cx);
        orchestrate::install(cx, &run, store, cfg, proxy).expect("orchestration")
    });
    let backend = Backend {
        store: rig.store.clone(),
        claude_bin: Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(bin),
    };
    cx.update(|cx| set_hub(None, Some(calls), cx));
    // Built as every real window is (a window root over the cached workspace), so dialogs can open.
    let mut made = None;
    let window = cx.add_window(|window, cx| {
        let ws = cx.new(|cx| {
            let mut ws = Workspace::new(home.clone(), Some(accounts), config, None, backend, window, cx);
            ws.claim_hub(window, cx);
            window.focus(&ws.focus, cx);
            ws
        });
        made = Some(ws.clone());
        let shell = cx.new(|_| super::cached_workspace::CachedWorkspace(ws.into(), false));
        crate::ui::window_root(shell.into(), window, cx)
    });
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    let ws = made.expect("the window was built");
    cx.run_until_parked();
    wait_until(cx, "projects loaded", |cx| {
        ws.read_with(cx, |ws, _| ws.projects.len() == 4)
    });
    (
        Outside {
            rig,
            ws,
            settings,
            data,
            runs,
        },
        cx,
    )
}

impl Outside {
    /// A client for `account`, made as the Connect dialog makes it (waiting for approval). Returns its id.
    pub fn connect_app(&self, name: &str, account: &str, cx: &mut VisualTestContext) -> String {
        self.ws.update(cx, |ws, cx| {
            ws.connect_outside_app(
                name,
                skyelab_core::outside_clients::Kind::ClaudeCode,
                account,
                cx,
            )
            .expect("client made")
        })
    }

    pub fn approve(&self, id: &str, cx: &mut VisualTestContext) {
        self.ws.update(cx, |ws, cx| {
            ws.approve_outside_app(id, cx).expect("approved")
        });
        cx.run_until_parked();
    }

    pub fn revoke(&self, id: &str, cx: &mut VisualTestContext) {
        self.ws
            .update(cx, |ws, cx| ws.revoke_outside_app(id, cx).expect("revoked"));
        cx.run_until_parked();
    }

    /// The client the approval dialog asks about now, if any: (client id, the name it shows).
    pub fn prompt(&self, cx: &mut VisualTestContext) -> Option<(String, String)> {
        self.ws
            .read_with(cx, |ws, cx| ws.outside_approval_prompt(cx))
    }

    /// The real bridge for `client` (or none), in-process, over a socket pair.
    pub fn bridge(&self, client: Option<&str>) -> Bridge {
        Self::bridge_in(&self.runs, &self.data, client)
    }

    /// [`Outside::bridge`] from another thread, where only the paths are at hand.
    pub fn bridge_at(runs: &Path, data: &Path, client: &str) -> Bridge {
        Self::bridge_in(runs, data, Some(client))
    }

    fn bridge_in(runs: &Path, data: &Path, client: Option<&str>) -> Bridge {
        let (ours, theirs) = UnixStream::pair().expect("pair");
        let (input, output) = (theirs.try_clone().expect("clone"), theirs);
        let (runs, data, client) = (
            runs.to_path_buf(),
            data.to_path_buf(),
            client.map(str::to_owned),
        );
        let handle = std::thread::spawn(move || {
            let _ = skyelab_agent::mcp::bridge::run(&runs, &data, client.as_deref(), input, output);
        });
        let mut b = Bridge {
            reader: BufReader::new(ours.try_clone().expect("clone")),
            writer: ours,
            next: 0,
            _thread: handle,
        };
        let init = b.request(
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {},
                   "clientInfo": {"name": "claude-code", "version": "2.1.0"}}),
        );
        assert!(init.get("result").is_some(), "initialize: {init}");
        b
    }
}

pub(super) struct Bridge {
    reader: BufReader<UnixStream>,
    writer: UnixStream,
    next: i64,
    _thread: std::thread::JoinHandle<()>,
}

impl Bridge {
    pub fn request(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let msg = json!({"jsonrpc": "2.0", "id": self.next, "method": method, "params": params});
        writeln!(self.writer, "{msg}").expect("send");
        let mut line = String::new();
        self.reader.read_line(&mut line).expect("answer");
        serde_json::from_str(&line).unwrap_or_else(|e| panic!("bad answer {line:?}: {e}"))
    }

    /// A tool call from a thread that isn't the test's (it blocks): (is_error, its text).
    pub fn call_blocking(&mut self, tool: &str, args: Value) -> (bool, String) {
        let answer = self.request("tools/call", json!({"name": tool, "arguments": args}));
        tool_answer(&answer)
    }

    /// A tool call from the test thread, which keeps running the app (starts and sends need its UI thread).
    pub fn call_in(&mut self, cx: &mut VisualTestContext, tool: &str, args: Value) -> (bool, String) {
        self.next += 1;
        let msg = json!({"jsonrpc": "2.0", "id": self.next, "method": "tools/call",
                         "params": {"name": tool, "arguments": args}});
        writeln!(self.writer, "{msg}").expect("send");
        self.reader
            .get_ref()
            .set_read_timeout(Some(std::time::Duration::from_millis(20)))
            .expect("timeout");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(90);
        let mut line = String::new();
        while !line.ends_with('\n') {
            assert!(std::time::Instant::now() < deadline, "no answer to {tool}");
            let _ = self.reader.read_line(&mut line);
            cx.run_until_parked();
        }
        self.reader.get_ref().set_read_timeout(None).expect("timeout");
        let answer: Value = serde_json::from_str(&line).unwrap_or_else(|e| panic!("bad answer {line:?}: {e}"));
        tool_answer(&answer)
    }
}

fn tool_answer(answer: &Value) -> (bool, String) {
    {
        let result = &answer["result"];
        let text = result["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        (result["isError"].as_bool().unwrap_or(true), text)
    }
}


/// Blocks until an outside call sits on the UI thread's queue, without running the UI thread meanwhile.
pub(super) fn wait_until_queued(ws: &Entity<Workspace>, cx: &mut VisualTestContext) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !ws.read_with(cx, |ws, cx| ws.outside_calls_queued(cx) > 0) {
        assert!(
            std::time::Instant::now() < deadline,
            "no outside call was queued"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// A started thread's id from a `start_thread` answer.
pub(super) fn started(text: &str) -> i64 {
    let v: Value = serde_json::from_str(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    v["thread_id"].as_i64().expect("thread_id")
}

/// The `fake_env` line the thread's agent printed: its `CLAUDE_CONFIG_DIR`.
pub(super) fn config_dir_of(store: &SharedStore, thread: i64) -> Option<String> {
    let rows = store
        .lock()
        .expect("lock")
        .events_since(thread, 0)
        .expect("events");
    rows.iter()
        .filter_map(|e| super::thread_model::Record::from_row(&e.kind, &e.payload_json).ok())
        .find_map(|r| match r {
            super::thread_model::Record::Agent(skyelab_agent::Event::Unknown(v))
                if v["type"] == "fake_env" =>
            {
                v["config_dir"].as_str().map(str::to_owned)
            }
            _ => None,
        })
}
