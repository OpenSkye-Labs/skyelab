//! Acceptance (#131): Cursor can't be asked before a tool runs, so when it starts a call whose input holds a hidden
//! character SkyeLab stops the turn at once, in every mode, and ends it with an error that says the command may
//! already have run and shows it escaped. Nothing runs the real `cursor-agent`.
#![cfg(unix)]

use skyelab_agent::{Block, Event, Launch, Mode, start_with_bin};
use skyelab_core::{Account, AccountsConfig, Binding, Provider};
use std::path::Path;
use std::time::{Duration, Instant};

#[test]
fn a_hidden_tool_call_stops_the_turn_in_every_mode() {
    for mode in [Mode::Default, Mode::AcceptEdits, Mode::Plan, Mode::Bypass] {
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
            begun.elapsed() < Duration::from_secs(5),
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
