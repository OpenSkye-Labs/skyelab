//! Criteria 3–10, 15, 16: the real `skyelab` binary as a CLI, against the real outside-MCP `Server` (a unix socket, or
//! the named pipe on Windows) whose host is a test double. The real app's account rules are criterion 11's test
//! (`workspace/outside_cli_test.rs`). Runs on every OS, Windows included; debug builds only, since a release build
//! ignores SKYELAB_CLI_DIRS and its CLI would reach the user's real SkyeLab.
#![cfg(debug_assertions)]

mod cli_rig;

use cli_rig::{NASTY, code, rig, stderr, stdout};
use serde_json::{Value, json};
use skyelab_agent::mcp::OutsideState;
use std::time::{Duration, Instant};

const VERSION_LINES: [&[&str]; 5] = [
    &["--version"],
    &["-V"],
    &["version"],
    &["--json", "--version"],
    &["--account", "work", "-V"],
];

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
    let texts: Vec<&str> = lines
        .iter()
        .map(|l| l["text"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(
        texts,
        ["first chunk", "second chunk"],
        "one line per chunk, none per quiet poll"
    );

    let out = r.run(&["thread", "show", "9", "--follow"]);
    assert_eq!(
        code(&out),
        1,
        "a turn that ended in an error: {}",
        stderr(&out)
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
    assert!(!stderr(&out).contains(&r.token) && !stdout(&out).contains(&r.token));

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

#[test]
fn a_folder_bound_to_another_account_is_never_given_its_ancestor_project() {
    let r = rig(OutsideState::Allowed, true);
    let other = r.outer.join("other");
    let out = r.run(&[
        "thread",
        "start",
        "--account",
        "work",
        "--project",
        other.to_str().expect("utf-8"),
        "x",
    ]);
    assert_eq!(code(&out), 6, "{}", stderr(&out));
    assert!(
        stderr(&out).contains("'me'"),
        "names the folder's account: {}",
        stderr(&out)
    );
    let out = r.run_in(&["thread", "start", "--account", "work", "x"], &other, None);
    assert_eq!(code(&out), 6, "{}", stderr(&out));
    assert!(
        r.host.calls().iter().all(|(n, _)| n != "start_thread"),
        "nothing started"
    );
}

#[test]
fn help_prints_usage_and_never_reaches_skyelab() {
    for running in [true, false] {
        let r = rig(OutsideState::Waiting, running);
        for line in [
            &["--help"][..],
            &["-h"],
            &["help"],
            &["thread", "start", "--help"],
        ] {
            let out = r.run(line);
            assert_eq!(code(&out), 0, "{line:?}: {}", stderr(&out));
            assert!(
                stdout(&out).starts_with("Usage: skyelab"),
                "{line:?}: {}",
                stdout(&out)
            );
        }
        let out = r.run(&["thread", "start", "--help"]);
        assert!(stdout(&out).contains("--worktree") && !stdout(&out).contains("thread stop"));
        assert!(
            r.host.hellos.lock().expect("lock").is_empty(),
            "help said hello"
        );
        assert!(r.host.calls().is_empty(), "help called a tool");
    }
}

/// #158: `--version`, `-V` and `version` print the version and exit 0, running or not, with no data dir.
#[test]
fn version_prints_and_never_reaches_skyelab() {
    let want = format!("skyelab {}\n", env!("CARGO_PKG_VERSION"));
    for running in [true, false] {
        let r = rig(OutsideState::Waiting, running);
        for line in VERSION_LINES {
            let out = r.run(line);
            assert_eq!(code(&out), 0, "{line:?}: {}", stderr(&out));
            assert_eq!(stdout(&out), want, "{line:?}");
        }
        assert!(
            r.host.hellos.lock().expect("lock").is_empty(),
            "version said hello"
        );
        assert!(r.host.calls().is_empty(), "version called a tool");
    }
    // No HOME and no data-dir override: still the version, never "no data or config folder".
    let mut bare = std::process::Command::new(env!("CARGO_BIN_EXE_skyelab"));
    bare.arg("--version").env_clear();
    // A deadline: before the fix this line started the app.
    let out =
        skyelab_core::process::output_within(&mut bare, None, std::time::Duration::from_secs(60))
            .expect("ran");
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(stdout(&out), want);
}
