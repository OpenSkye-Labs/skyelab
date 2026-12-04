//! Terminals another device opens here (1.13), on the real daemon with real PTYs: the Terminal scope, the folder's
//! account env (never the parent's), the caps, and every shell ending with its connection.
#![cfg(unix)]

mod common;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::*;
use skyelab_core::{Account, AccountsConfig, DeviceScope};
use skyelab_daemon::testing::{FakeTailnet, Peer, approvals};
use skyelab_daemon::{Backend, NotWired, StoreBackend};
use skyelab_protocol::{
    Call, ErrorCode, MAX_TERMINAL_INPUT, MAX_TERMINALS_PER_DEVICE, Reply, ServerMessage,
    TerminalEvent, terminal_data, terminal_input,
};
use skyelab_store::{NewThread, Store};

struct Rig {
    daemon: skyelab_daemon::Daemon,
    project: i64,
    thread: i64,
    /// A thread of the project whose folder is outside it (`elsewhere`, bound to the same account).
    stray: i64,
    /// A thread in a SkyeLab worktree of the project (`app/.skyelab/worktrees/w`).
    worktree: i64,
    script: i64,
    account_dir: PathBuf,
    _home: tempfile::TempDir,
}

fn rig(scopes: Vec<DeviceScope>) -> Rig {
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

fn terminal_rig() -> Rig {
    rig(vec![DeviceScope::OperateThreads, DeviceScope::Terminal])
}

fn open_call(rig: &Rig, terminal_id: u64) -> Call {
    open_in(terminal_id, rig.project, None, None)
}

fn open_in(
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

fn write(ws: &mut Client, id: u64, terminal_id: u64, text: &str) {
    let data = terminal_data(text.as_bytes());
    send(ws, id, Call::TerminalWrite { terminal_id, data });
}

/// Reads until request `id` is answered: its result, plus everything `terminal_id` printed meanwhile.
fn answer(ws: &mut Client, id: u64, out: &mut String) -> Result<Reply, skyelab_protocol::RpcError> {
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
fn read_until(ws: &mut Client, out: &mut String, want: &str) {
    read_while(ws, out, |o| !o.contains(want));
}

fn read_while(ws: &mut Client, out: &mut String, more: impl Fn(&str) -> bool) {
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

#[test]
fn without_the_terminal_scope_nothing_opens() {
    let rig = rig(vec![DeviceScope::OperateThreads]);
    let mut ws = connect_hello(rig.daemon.local_addrs()[0]);
    send(&mut ws, 2, open_call(&rig, 1));
    let err = answer(&mut ws, 2, &mut String::new()).expect_err("refused");
    assert_eq!(err.code, ErrorCode::NotPermitted);
    assert!(err.message.contains("Terminal"), "{}", err.message);
    write(&mut ws, 3, 1, "echo no\n");
    let err = answer(&mut ws, 3, &mut String::new()).expect_err("refused");
    assert_eq!(err.code, ErrorCode::NotPermitted);
}

#[test]
fn a_command_runs_in_the_project_folder_and_a_script_runs_there_too() {
    let rig = terminal_rig();
    let mut ws = connect_hello(rig.daemon.local_addrs()[0]);
    let mut out = String::new();
    send(&mut ws, 2, open_call(&rig, 1));
    answer(&mut ws, 2, &mut out).expect("opened");
    write(&mut ws, 3, 1, "echo HI_$((1+2)) \"$(pwd -P)\"\n");
    answer(&mut ws, 3, &mut out).expect("written");
    read_until(&mut ws, &mut out, "HI_3 /");
    assert!(out.contains("/app"), "{out}");

    let mut out = String::new();
    send(
        &mut ws,
        4,
        open_in(2, rig.project, Some(rig.thread), Some(rig.script)),
    );
    answer(&mut ws, 4, &mut out).expect("opened");
    read_until(&mut ws, &mut out, "SCRIPT_42");
}

#[test]
fn a_project_or_thread_that_isnt_here_is_refused() {
    let rig = terminal_rig();
    let mut ws = connect_hello(rig.daemon.local_addrs()[0]);
    let mut out = String::new();
    send(&mut ws, 2, open_in(1, 999, None, None));
    assert_eq!(
        answer(&mut ws, 2, &mut out).expect_err("no project").code,
        ErrorCode::NotFound
    );
    send(&mut ws, 3, open_in(1, rig.project, Some(999), None));
    assert_eq!(
        answer(&mut ws, 3, &mut out).expect_err("no thread").code,
        ErrorCode::NotFound
    );
    // The failed opens freed their id.
    send(&mut ws, 4, open_call(&rig, 1));
    answer(&mut ws, 4, &mut out).expect("opened");
}

#[test]
fn input_and_open_terminals_are_capped() {
    let rig = terminal_rig();
    let addr = rig.daemon.local_addrs()[0];
    let mut ws = connect_hello(addr);
    let mut out = String::new();
    send(&mut ws, 2, open_call(&rig, 1));
    answer(&mut ws, 2, &mut out).expect("opened");
    send(
        &mut ws,
        3,
        Call::TerminalWrite {
            terminal_id: 1,
            data: terminal_data(&vec![b'a'; MAX_TERMINAL_INPUT + 1]),
        },
    );
    assert_eq!(
        answer(&mut ws, 3, &mut out).expect_err("too big").code,
        ErrorCode::BadRequest
    );
    // The same id twice on one connection is refused.
    send(&mut ws, 4, open_call(&rig, 1));
    assert_eq!(
        answer(&mut ws, 4, &mut out).expect_err("dup").code,
        ErrorCode::BadRequest
    );
    // The cap is per device, across its connections.
    let mut other = connect_hello(addr);
    for n in 2..=MAX_TERMINALS_PER_DEVICE as u64 {
        send(&mut other, n, open_call(&rig, n));
        answer(&mut other, n, &mut out).expect("under the cap");
    }
    send(&mut ws, 99, open_call(&rig, 99));
    let err = answer(&mut ws, 99, &mut out).expect_err("over the cap");
    assert_eq!(err.code, ErrorCode::TooManyRequests);
    // Closing one frees its slot.
    send(&mut other, 100, Call::TerminalClose { terminal_id: 2 });
    answer(&mut other, 100, &mut out).expect("closed");
    send(&mut ws, 101, open_call(&rig, 99));
    answer(&mut ws, 101, &mut out).expect("a slot again");
}

fn alive(pid: &str) -> bool {
    std::process::Command::new("kill")
        .args(["-0", pid])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[test]
fn closing_the_connection_kills_its_shells_and_their_jobs() {
    let rig = terminal_rig();
    let mut ws = connect_hello(rig.daemon.local_addrs()[0]);
    let mut out = String::new();
    send(&mut ws, 2, open_call(&rig, 1));
    answer(&mut ws, 2, &mut out).expect("opened");
    // A foreground job that ignores the hangup, so only the kill after the grace ends it.
    write(
        &mut ws,
        3,
        1,
        "echo PID=$$; exec sh -c 'trap \"\" HUP; sleep 600'\n",
    );
    answer(&mut ws, 3, &mut out).expect("written");
    // The typed line echoes back as `PID=$$`: the printed one is the one with digits.
    let pid = |out: &str| -> Option<String> {
        out.split("PID=")
            .map(|s| {
                s.chars()
                    .take_while(char::is_ascii_digit)
                    .collect::<String>()
            })
            .find(|p| !p.is_empty())
    };
    read_while(&mut ws, &mut out, |o| pid(o).is_none());
    let pid = pid(&out).expect("pid");
    assert!(alive(&pid), "the shell runs");
    drop(ws);
    let until = Instant::now() + Duration::from_secs(10);
    while alive(&pid) {
        assert!(Instant::now() < until, "pid {pid} outlived its connection");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Re-runs [`child_env_is_the_folders_account`] in a process whose own env holds another `CLAUDE_CONFIG_DIR` and a
/// secret, as the app's would.
#[test]
fn the_shell_never_inherits_the_parents_config_dir_or_secrets() {
    let status = std::process::Command::new(std::env::current_exe().expect("exe"))
        .args(["--exact", "child_env_is_the_folders_account", "--ignored"])
        .env("CLAUDE_CONFIG_DIR", "/parent/claude")
        .env("SKYELAB_TEST_SECRET", "hunter2")
        .env("SKYELAB_ENV_CHILD", "1")
        .output()
        .expect("run child");
    let stdout = String::from_utf8_lossy(&status.stdout);
    assert!(
        status.status.success() && stdout.contains("1 passed"),
        "the child test didn't pass: {stdout}"
    );
}

#[test]
#[ignore = "run by the_shell_never_inherits_the_parents_config_dir_or_secrets"]
fn child_env_is_the_folders_account() {
    assert_eq!(
        std::env::var("SKYELAB_ENV_CHILD").as_deref(),
        Ok("1"),
        "run through its parent test"
    );
    let rig = terminal_rig();
    let mut ws = connect_hello(rig.daemon.local_addrs()[0]);
    let mut out = String::new();
    send(&mut ws, 2, open_call(&rig, 1));
    answer(&mut ws, 2, &mut out).expect("opened");
    write(
        &mut ws,
        3,
        1,
        "echo \"CFG=$CLAUDE_CONFIG_DIR SECRET=${SKYELAB_TEST_SECRET:-none} END\"\n",
    );
    answer(&mut ws, 3, &mut out).expect("written");
    let want = format!("CFG={} SECRET=none END", rig.account_dir.display());
    read_until(&mut ws, &mut out, &want);
    assert!(!out.contains("/parent/claude"), "{out}");
}

#[test]
fn turning_terminal_off_ends_even_a_silent_shell_and_says_so() {
    let rig = terminal_rig();
    let mut ws = connect_hello(rig.daemon.local_addrs()[0]);
    let mut out = String::new();
    send(&mut ws, 2, open_call(&rig, 1));
    answer(&mut ws, 2, &mut out).expect("opened");
    write(&mut ws, 3, 1, "echo PID=$$; exec sleep 600\n");
    answer(&mut ws, 3, &mut out).expect("written");
    let pid = |out: &str| -> Option<String> {
        out.split("PID=")
            .map(|s| {
                s.chars()
                    .take_while(char::is_ascii_digit)
                    .collect::<String>()
            })
            .find(|p| !p.is_empty())
    };
    read_while(&mut ws, &mut out, |o| pid(o).is_none());
    let pid = pid(&out).expect("pid");
    rig.daemon.set_scopes(vec![(
        approvals()[0].clone(),
        vec![DeviceScope::OperateThreads],
    )]);
    let until = Instant::now() + Duration::from_secs(10);
    while alive(&pid) {
        assert!(
            Instant::now() < until,
            "pid {pid} outlived its Terminal scope"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    // The device hears that it ended, so its pane doesn't freeze.
    loop {
        if let Some(ServerMessage::Terminal(TerminalEvent::Exited { terminal_id: 1 })) =
            recv(&mut ws)
        {
            break;
        }
    }
}

#[test]
fn a_close_sent_while_opening_frees_the_slot_and_ends_the_shell() {
    let rig = terminal_rig();
    let mut ws = connect_hello(rig.daemon.local_addrs()[0]);
    let n = MAX_TERMINALS_PER_DEVICE as u64 + 4;
    for t in 1..=n {
        send(&mut ws, 100 + t, open_call(&rig, t));
        send(&mut ws, 200 + t, Call::TerminalClose { terminal_id: t });
    }
    // Replies come in any order: wait for all of them.
    let mut waiting: std::collections::HashSet<u64> =
        (1..=n).flat_map(|t| [100 + t, 200 + t]).collect();
    while !waiting.is_empty() {
        match recv(&mut ws).expect("connection closed") {
            ServerMessage::Response { id, .. } | ServerMessage::Error { id: Some(id), .. } => {
                waiting.remove(&id);
            }
            _ => {}
        }
    }
    // However the two raced, no terminal is left open: each was closed.
    let mut out = String::new();
    for t in 1..=n {
        write(&mut ws, 300 + t, t, "");
        let err = answer(&mut ws, 300 + t, &mut out).expect_err("closed");
        assert_eq!(err.code, ErrorCode::NotFound, "terminal {t} still open");
    }
}

#[test]
fn a_threads_folder_must_be_its_projects_or_a_worktree_in_it() {
    let rig = terminal_rig();
    let mut ws = connect_hello(rig.daemon.local_addrs()[0]);
    let mut out = String::new();
    send(&mut ws, 2, open_in(1, rig.project, Some(rig.stray), None));
    let err = answer(&mut ws, 2, &mut out).expect_err("outside its project");
    assert_eq!(err.code, ErrorCode::NotPermitted, "{}", err.message);
    send(
        &mut ws,
        3,
        open_in(2, rig.project, Some(rig.worktree), None),
    );
    answer(&mut ws, 3, &mut out).expect("its worktree opens");
    write(&mut ws, 4, 2, "echo \"WT=$(pwd -P)\"\n");
    answer(&mut ws, 4, &mut out).expect("written");
    read_until(&mut ws, &mut out, "WT=/");
    assert!(out.contains(".skyelab/worktrees/w"), "{out}");
}

#[test]
fn a_close_never_frees_a_slot_while_its_shell_still_starts() {
    let rig = terminal_rig();
    let mut ws = connect_hello(rig.daemon.local_addrs()[0]);
    let mut out = String::new();
    let full = MAX_TERMINALS_PER_DEVICE as u64;
    for t in 1..full {
        send(&mut ws, t, open_call(&rig, t));
        answer(&mut ws, t, &mut out).expect("under the cap");
    }
    // The last slot: opened, closed at once, and another open right behind it.
    send(&mut ws, 100, open_call(&rig, full));
    send(&mut ws, 101, Call::TerminalClose { terminal_id: full });
    send(&mut ws, 102, open_call(&rig, full + 1));
    let err = answer(&mut ws, 102, &mut out).expect_err("the closing shell still holds its slot");
    assert_eq!(err.code, ErrorCode::TooManyRequests);
}

/// A foreground job under job control runs in a process group of its own: ending the shell's group alone would leave
/// one that ignores the hangup running.
#[test]
fn closing_the_connection_kills_a_foreground_job_in_its_own_group() {
    let rig = terminal_rig();
    let mut ws = connect_hello(rig.daemon.local_addrs()[0]);
    let mut out = String::new();
    send(&mut ws, 2, open_call(&rig, 1));
    answer(&mut ws, 2, &mut out).expect("opened");
    write(
        &mut ws,
        3,
        1,
        "set -m; sh -c 'trap \"\" HUP; echo JOB=$$ GROUP=$(ps -o pgid= -p $$ | tr -d \" \"); sleep 600'\n",
    );
    answer(&mut ws, 3, &mut out).expect("written");
    // The typed line echoes back as `JOB=$$`: the printed one has digits.
    let after = |out: &str, key: &str| -> Option<String> {
        out.split(key)
            .map(|s| {
                s.chars()
                    .take_while(char::is_ascii_digit)
                    .collect::<String>()
            })
            .find(|p| !p.is_empty())
    };
    read_while(&mut ws, &mut out, |o| after(o, "GROUP=").is_none());
    let job = after(&out, "JOB=").expect("job pid");
    assert_eq!(
        after(&out, "GROUP=").as_deref(),
        Some(job.as_str()),
        "the job leads its own group"
    );
    drop(ws);
    let until = Instant::now() + Duration::from_secs(10);
    while alive(&job) {
        if Instant::now() > until {
            // Never leave it behind, then fail.
            let _ = std::process::Command::new("kill")
                .args(["-9", "--", &format!("-{job}")])
                .status();
            panic!("job {job} outlived its connection");
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}
