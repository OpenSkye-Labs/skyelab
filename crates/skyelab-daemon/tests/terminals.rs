//! Terminals another device opens here (1.13), on the real daemon with real PTYs: the Terminal scope, the folder's
//! account env (never the parent's), the caps, and every shell ending with its connection.
#![cfg(unix)]

mod common;

use std::time::{Duration, Instant};

use common::terminal::*;
use common::*;
use skyelab_core::DeviceScope;
use skyelab_daemon::testing::approvals;
use skyelab_protocol::{ErrorCode, ServerMessage, TerminalEvent};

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
        // The connection stays open: only the shells end.
        let msg = recv(&mut ws).expect("the connection closed before the exit arrived");
        if let ServerMessage::Terminal(TerminalEvent::Exited { terminal_id: 1 }) = msg {
            break;
        }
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

/// Turning Terminal off ends the device's shells. When a shell has to be ended on the calling thread (no end thread
/// could start), that must happen after every daemon lock is let go: ending it counts it out under the access lock.
#[test]
fn turning_terminal_off_never_ends_a_shell_under_a_lock() {
    skyelab_terminal::end_inline_for_test();
    let rig = terminal_rig();
    let mut ws = connect_hello(rig.daemon.local_addrs()[0]);
    let mut out = String::new();
    send(&mut ws, 2, open_call(&rig, 1));
    answer(&mut ws, 2, &mut out).expect("opened");
    let (done, finished) = std::sync::mpsc::channel();
    let daemon = std::sync::Arc::new(rig.daemon);
    let off = daemon.clone();
    std::thread::spawn(move || {
        off.set_scopes(vec![(
            approvals()[0].clone(),
            vec![DeviceScope::OperateThreads],
        )]);
        let _ = done.send(());
    });
    finished
        .recv_timeout(Duration::from_secs(10))
        .expect("DEADLOCK: turning Terminal off hung while ending a shell under the access lock");
}
