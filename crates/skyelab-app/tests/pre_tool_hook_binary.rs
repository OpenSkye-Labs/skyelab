//! #129: the `skyelab` binary answers Claude's PreToolUse hook as the per-launch settings run it (through a shell, by
//! its quoted path): "ask" for a call holding a hidden character or anything unreadable, nothing for a clean call,
//! never "allow". It writes no files: it runs before SkyeLab touches any of its dirs.
#![cfg(unix)]

use std::io::Write as _;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Runs the hook command exactly as Claude would (`sh -c <command>`) with `input` on stdin, in an empty env and a
/// throwaway HOME; its stdout and exit code.
fn run(input: &str, home: &std::path::Path) -> (String, i32) {
    let exe = std::fs::canonicalize(env!("CARGO_BIN_EXE_skyelab")).expect("canonical");
    let settings = skyelab_agent::pre_tool_hook::settings(&exe).expect("settings");
    let command = settings["PreToolUse"][0]["hooks"][0]["command"]
        .as_str()
        .expect("command")
        .to_owned();
    let mut child = Command::new("/bin/sh")
        .args(["-c", &command])
        .env_clear()
        .env("HOME", home)
        .env("PATH", "/usr/bin:/bin")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(input.as_bytes())
        .expect("write");
    let out = child.wait_with_output().expect("wait");
    (
        String::from_utf8(out.stdout).expect("utf8"),
        out.status.code().unwrap_or(-1),
    )
}

fn call(command: &str) -> String {
    serde_json::json!({"hook_event_name": "PreToolUse", "tool_name": "Bash", "tool_input": {"command": command}})
        .to_string()
}

#[test]
fn the_binary_asks_for_hidden_characters_and_stays_silent_otherwise() {
    let home = tempfile::tempdir().expect("home");
    let (out, code) = run(&call("echo \"abc\u{202E}def-gnp.exe\""), home.path());
    assert_eq!(code, 0);
    let v: serde_json::Value = serde_json::from_str(&out).expect("json reply");
    assert_eq!(v["hookSpecificOutput"]["permissionDecision"], "ask");

    let (out, code) = run(&call("echo hi"), home.path());
    assert_eq!((out.as_str(), code), ("", 0), "no opinion on a clean call");

    let (out, _) = run("garbage", home.path());
    assert!(out.contains("\"ask\""), "unreadable asks: {out}");
    assert!(!out.contains("\"allow\""));

    let left: Vec<_> = std::fs::read_dir(home.path()).expect("home").collect();
    assert!(
        left.is_empty(),
        "the hook wrote nothing under HOME: {left:?}"
    );
}

/// The extra time a tool call waits for the hook: printed for the PR (`--nocapture`), bounded loosely here.
#[test]
fn the_hook_is_quick() {
    let home = tempfile::tempdir().expect("home");
    run(&call("warm up"), home.path());
    let n = 20;
    let start = Instant::now();
    for _ in 0..n {
        run(&call("echo hi"), home.path());
    }
    let each = start.elapsed() / n;
    println!("pre-tool hook: {each:?} per tool call (mean of {n}, debug build)");
    assert!(each < Duration::from_secs(2), "{each:?}");
}
