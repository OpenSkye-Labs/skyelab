//! The rig the terminal tests (1.13) share: a served daemon over a store with one project bound to an account, its
//! threads and a script, and the calls and reads they make.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::*;
use skyelab_core::{Account, AccountsConfig, DeviceScope};
use skyelab_daemon::testing::{FakeTailnet, Peer, approvals};
use skyelab_daemon::{Backend, NotWired, StoreBackend};
use skyelab_protocol::{Call, Reply, ServerMessage, TerminalEvent, terminal_data, terminal_input};
use skyelab_store::{NewThread, Store};

pub struct Rig {
    pub daemon: skyelab_daemon::Daemon,
    pub project: i64,
    pub thread: i64,
    /// A thread of the project whose folder is outside it (`elsewhere`, bound to the same account).
    pub stray: i64,
    /// A thread in a SkyeLab worktree of the project (`app/.skyelab/worktrees/w`).
    pub worktree: i64,
    pub script: i64,
    pub account_dir: PathBuf,
    pub _home: tempfile::TempDir,
}

pub fn rig(scopes: Vec<DeviceScope>) -> Rig {
    let home = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(home.path()).expect("real home");
    let app = root.join("app");
    let elsewhere = root.join("elsewhere");
    let account_dir = root.join("claude-work");
    for d in [&app, &elsewhere, &account_dir] {
        std::fs::create_dir_all(d).expect("dirs");
    }
    let mut config = AccountsConfig {
        accounts: vec![Account {
            id: "work".into(),
            label: "Work".into(),
            config_dir: account_dir.clone(),
            provider: Default::default(),
            gh_config_dir: None,
            ssh_agent: false,
        }],
        ..AccountsConfig::default()
    };
    skyelab_core::onboarding::bind_project(&mut config, &app, "work").expect("bind");
    skyelab_core::onboarding::bind_project(&mut config, &elsewhere, "work").expect("bind");
    let tree = app.join(".skyelab/worktrees/w");
    std::fs::create_dir_all(&tree).expect("worktree dir");
    let accounts = root.join("accounts.toml");
    config.save(&accounts).expect("save accounts");
    let store = Store::open_in_memory().expect("store");
    let project = store.create_project("app", &app).expect("project").id;
    let thread = store
        .create_thread(&NewThread {
            project_id: project,
            title: "t",
            cwd: &app,
            account_id: "work",
            status: "idle",
        })
        .expect("thread")
        .id;
    let new = |cwd: &std::path::Path| {
        store
            .create_thread(&NewThread {
                project_id: project,
                title: "t",
                cwd,
                account_id: "work",
                status: "idle",
            })
            .expect("thread")
            .id
    };
    let stray = new(&elsewhere);
    let worktree = new(&app);
    store
        .set_thread_worktree(worktree, Some(&tree), Some("w"))
        .expect("worktree");
    let script = store
        .add_project_script(project, "Say", "echo SCRIPT_$((40+2))", false)
        .expect("script")
        .id;
    let backend: Arc<dyn Backend> = Arc::new(
        StoreBackend::shared(Arc::new(Mutex::new(store)), NotWired, Some(accounts))
            .with_home(Some(root.clone())),
    );
    let mut config = test_config();
    config.scopes = vec![(approvals()[0].clone(), scopes)];
    let daemon = start(FakeTailnet::new(Peer::Own), backend, config);
    Rig {
        daemon,
        project,
        thread,
        stray,
        worktree,
        script,
        account_dir,
        _home: home,
    }
}

pub fn terminal_rig() -> Rig {
    rig(vec![DeviceScope::OperateThreads, DeviceScope::Terminal])
}

pub fn open_call(rig: &Rig, terminal_id: u64) -> Call {
    open_in(terminal_id, rig.project, None, None)
}

pub fn open_in(
    terminal_id: u64,
    project_id: i64,
    thread_id: Option<i64>,
    script_id: Option<i64>,
) -> Call {
    Call::TerminalOpen {
        terminal_id,
        project_id,
        thread_id,
        script_id,
        cols: 80,
        rows: 24,
    }
}

pub fn write(ws: &mut Client, id: u64, terminal_id: u64, text: &str) {
    let data = terminal_data(text.as_bytes());
    send(ws, id, Call::TerminalWrite { terminal_id, data });
}

/// Reads until request `id` is answered: its result, plus everything `terminal_id` printed meanwhile.
pub fn answer(
    ws: &mut Client,
    id: u64,
    out: &mut String,
) -> Result<Reply, skyelab_protocol::RpcError> {
    loop {
        match recv(ws).expect("connection closed") {
            ServerMessage::Response { id: got, result } if got == id => return Ok(result),
            ServerMessage::Error {
                id: Some(got),
                error,
            } if got == id => return Err(error),
            ServerMessage::Terminal(TerminalEvent::Output { data, .. }) => {
                out.push_str(&String::from_utf8_lossy(
                    &terminal_input(&data).expect("b64"),
                ));
            }
            _ => {}
        }
    }
}

/// Reads output until it contains `want`, within ten seconds.
pub fn read_until(ws: &mut Client, out: &mut String, want: &str) {
    read_while(ws, out, |o| !o.contains(want));
}

pub fn read_while(ws: &mut Client, out: &mut String, more: impl Fn(&str) -> bool) {
    let until = Instant::now() + Duration::from_secs(10);
    while more(out) {
        assert!(
            Instant::now() < until,
            "never printed what was wanted: {out:?}"
        );
        if let Some(ServerMessage::Terminal(TerminalEvent::Output { data, .. })) = recv(ws) {
            out.push_str(&String::from_utf8_lossy(
                &terminal_input(&data).expect("b64"),
            ));
        }
    }
}

pub fn alive(pid: &str) -> bool {
    std::process::Command::new("kill")
        .args(["-0", pid])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}
