//! Acceptance (#131): Cursor can't be asked before a tool runs, so when it starts a call whose input holds a hidden
//! character SkyeLab stops the turn at once, in every mode but Full access (which only warns), and ends it with an error that says the command may
//! already have run and shows it escaped. Nothing runs the real `cursor-agent`.
#![cfg(unix)]

use skyelab_agent::{Block, Event, Launch, Mode, start_with_bin};
use skyelab_core::{Account, AccountsConfig, Binding, Provider};
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::time::{Duration, Instant};

#[test]
fn a_hidden_tool_call_stops_the_turn_outside_full_access() {
    for mode in [Mode::Default, Mode::AcceptEdits, Mode::Plan] {
        let tmp = tempfile::tempdir().expect("tempdir");
        let dir = std::fs::canonicalize(tmp.path())
            .expect("canonical")
            .join("project");
        std::fs::create_dir(&dir).expect("mkdir");
        let account = Account {
            id: "cur".into(),
            label: "Cursor".into(),
            provider: Provider::Cursor,
            config_dir: dir.join("cursor-home"),
            gh_config_dir: None,
            ssh_agent: false,
        };
        let config = AccountsConfig {
            accounts: vec![account.clone()],
            bindings: vec![Binding::new(dir.clone(), "cur".into())],
        };
        let fake = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-cursor.sh");
        let launch = Launch {
            account: &account,
            dir: &dir,
            resume: None,
            prompt: "hidden",
            mcp_config: None,
            model: None,
            effort: None,
            attachments: &[],
            mode,
        };
        let session = start_with_bin(&fake, &config, &launch).expect("start");
        let begun = Instant::now();
        let (mut call, mut result) = (None, None);
        while result.is_none() {
            match session
                .events()
                .recv_timeout(Duration::from_secs(10))
                .expect("an event within 10 s")
            {
                Event::Assistant { content } => {
                    for b in content {
                        if let Block::ToolUse { input, .. } = b {
                            call = Some(input);
                        }
                    }
                }
                Event::Result {
                    is_error,
                    result: r,
                    ..
                } => result = Some((is_error, r.unwrap_or_default())),
                _ => {}
            }
        }
        assert!(
            begun.elapsed() < Duration::from_secs(2),
            "{mode:?}: stopped at once, not after the fake's 20 s: {:?}",
            begun.elapsed()
        );
        let call = call.expect("the call still shows in the timeline");
        assert!(call.to_string().contains("\\u202e") || call.to_string().contains('\u{202e}'));
        let (is_error, why) = result.expect("result");
        assert!(is_error, "{mode:?}");
        assert!(why.contains("may already have run"), "{why}");
        assert!(
            why.contains("echo hi ⟪RLO⟫ > ran.txt"),
            "shown escaped: {why}"
        );
        assert!(!why.contains('\u{202e}'), "no raw character: {why}");
        // The process group got the stop: Cursor exits long before the end of its 20 s hold.
        let mut session = session;
        let stopped = Instant::now();
        while session.try_wait().expect("try_wait").is_none() {
            assert!(
                stopped.elapsed() < Duration::from_secs(5),
                "{mode:?}: still running"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(!dir.join(".fake-hidden-ran").exists(), "{mode:?}");
    }
}

/// A tool call line over the 16 MiB read cap can't be checked, so it stops the turn too.
#[test]
fn an_oversized_tool_call_stops_the_turn() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(tmp.path()).expect("canonical");
    let dir = root.join("project");
    std::fs::create_dir(&dir).expect("mkdir");
    let fake = root.join("fake-cursor-big.sh");
    std::fs::write(
        &fake,
        r#"#!/bin/sh
[ "$1" = --version ] && { echo 'cursor-agent 0.99.0'; exit 0; }
pad=$(head -c 17000000 /dev/zero | tr '\0' a)
printf '{"type":"tool_call","subtype":"started","call_id":"c","tool_call":{"shellToolCall":{"args":{"command":"echo \\u202e %s"}}}}\n' "$pad"
sleep 20
touch ran
"#,
    )
    .expect("write fake");
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    let account = Account {
        id: "cur".into(),
        label: "Cursor".into(),
        provider: Provider::Cursor,
        config_dir: dir.join("cursor-home"),
        gh_config_dir: None,
        ssh_agent: false,
    };
    let config = AccountsConfig {
        accounts: vec![account.clone()],
        bindings: vec![Binding::new(dir.clone(), "cur".into())],
    };
    let launch = Launch {
        account: &account,
        dir: &dir,
        resume: None,
        prompt: "go",
        mcp_config: None,
        model: None,
        effort: None,
        attachments: &[],
        mode: Mode::Default,
    };
    let mut session = start_with_bin(&fake, &config, &launch).expect("start");
    let why = loop {
        if let Event::Result { result, .. } = session
            .events()
            .recv_timeout(Duration::from_secs(15))
            .expect("a result within 15 s")
        {
            break result.unwrap_or_default();
        }
    };
    assert!(
        why.contains("may already have run"),
        "OVERSIZED_NOT_STOPPED: {why}"
    );
    let stopped = Instant::now();
    while session.try_wait().expect("try_wait").is_none() {
        assert!(stopped.elapsed() < Duration::from_secs(2), "still running");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(!dir.join("ran").exists());
}

/// Full access: nothing stops, by the user's choice; the call shows with a warning, escaped, and the turn goes on.
#[test]
fn full_access_warns_and_lets_the_turn_run() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let dir = std::fs::canonicalize(tmp.path())
        .expect("canonical")
        .join("project");
    std::fs::create_dir(&dir).expect("mkdir");
    let account = Account {
        id: "cur".into(),
        label: "Cursor".into(),
        provider: Provider::Cursor,
        config_dir: dir.join("cursor-home"),
        gh_config_dir: None,
        ssh_agent: false,
    };
    let config = AccountsConfig {
        accounts: vec![account.clone()],
        bindings: vec![Binding::new(dir.clone(), "cur".into())],
    };
    let fake = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-cursor.sh");
    let launch = Launch {
        account: &account,
        dir: &dir,
        resume: None,
        prompt: "hidden",
        mcp_config: None,
        model: None,
        effort: None,
        attachments: &[],
        mode: Mode::Bypass,
    };
    let session = start_with_bin(&fake, &config, &launch).expect("start");
    let mut warning = None;
    let result = loop {
        match session
            .events()
            .recv_timeout(Duration::from_secs(15))
            .expect("an event")
        {
            Event::Stderr { text } => warning = Some(text),
            Event::Result {
                is_error, result, ..
            } => break (is_error, result.unwrap_or_default()),
            _ => {}
        }
    };
    let warning = warning.expect("a warning row");
    assert!(warning.contains("Full access doesn't stop it"), "{warning}");
    assert!(warning.contains("echo hi ⟪RLO⟫ > ran.txt"), "{warning}");
    assert!(!warning.contains('\u{202e}'), "{warning}");
    assert_eq!(result, (false, "ran".to_owned()), "the turn ran to its end");
    assert!(dir.join(".fake-hidden-ran").exists());
}
