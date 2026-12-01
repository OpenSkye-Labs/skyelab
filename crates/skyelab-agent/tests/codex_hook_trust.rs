//! Acceptance (#131): every Codex launch passes SkyeLab's hidden-character hook with `-c` (every tool, hooks forced
//! on), reads its hash from `hooks/list` and trusts exactly that in `thread/start`. A Codex that doesn't list the hook
//! as SkyeLab's own and enabled never opens the thread. Nothing runs the real `codex`.
#![cfg(unix)]

use serde_json::Value;
use skyelab_agent::{Event, Launch, Mode, start_with_bin};
use skyelab_core::{Account, AccountsConfig, Binding, Provider};
use std::path::{Path, PathBuf};
use std::time::Duration;

struct Fixture {
    _tmp: tempfile::TempDir,
    dir: PathBuf,
    account: Account,
    config: AccountsConfig,
}

fn bound() -> Fixture {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(tmp.path()).expect("canonical");
    let dir = root.join("project");
    std::fs::create_dir(&dir).expect("mkdir");
    let account = Account {
        id: "oai".into(),
        label: "OpenAI".into(),
        provider: Provider::Codex,
        config_dir: root.join("codex-home"),
        gh_config_dir: None,
        ssh_agent: false,
    };
    let config = AccountsConfig {
        accounts: vec![account.clone()],
        bindings: vec![Binding::new(dir.clone(), "oai".into())],
    };
    Fixture {
        _tmp: tmp,
        dir,
        account,
        config,
    }
}

/// The events of the first turn, through its `Result`, with the fake's reports.
fn first_turn(f: &Fixture, mode: Mode) -> (Vec<Event>, Vec<Value>) {
    let fake = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-codex.sh");
    let launch = Launch {
        account: &f.account,
        dir: &f.dir,
        resume: None,
        prompt: "hi",
        mcp_config: None,
        model: None,
        effort: None,
        attachments: &[],
        mode,
    };
    let session = start_with_bin(&fake, &f.config, &launch).expect("start");
    let (mut events, mut reports) = (Vec::new(), Vec::new());
    loop {
        match session
            .events()
            .recv_timeout(Duration::from_secs(60))
            .expect("event within 60 s")
        {
            Event::Unknown(v) if v["method"].as_str().is_some_and(|m| m.starts_with("fake/")) => {
                reports.push(v)
            }
            e @ Event::Result { .. } => {
                events.push(e);
                return (events, reports);
            }
            e => events.push(e),
        }
    }
}

fn request<'a>(reports: &'a [Value], method: &str) -> Option<&'a Value> {
    reports
        .iter()
        .find(|r| r["method"] == "fake/request" && r["params"]["method"] == method)
        .map(|r| &r["params"])
}

#[test]
fn every_mode_installs_the_hook_and_trusts_the_listed_hash() {
    for mode in [Mode::Default, Mode::AcceptEdits, Mode::Plan, Mode::Bypass] {
        let f = bound();
        let (events, reports) = first_turn(&f, mode);
        // The fake refuses thread/start unless hooks.state trusts its salted hash under its key.
        assert!(
            events.iter().any(|e| matches!(e, Event::Init { .. })),
            "{mode:?}: the thread opened: {events:?}"
        );
        let args = reports
            .iter()
            .find(|r| r["method"] == "fake/env")
            .and_then(|r| r["params"]["args"].as_str())
            .expect("fake/env args");
        assert!(
            args.contains(
                "-c hooks={PreToolUse=[{matcher=\"*\",hooks=[{type=\"command\",command=\""
            ),
            "{mode:?}: {args}"
        );
        assert!(args.contains(",timeout=3600}]}]}"), "{args}");
        assert!(args.contains("--codex-pre-tool-hook"), "{args}");
        assert!(args.contains("-c features.hooks=true"), "{args}");
        // hooks/list is asked before the thread opens.
        let list = request(&reports, "hooks/list").expect("hooks/list sent");
        assert_eq!(list["params"]["cwds"][0], f.dir.to_str().expect("utf-8"));
        let start = request(&reports, "thread/start").expect("thread/start sent");
        let state = start["params"]["config"]["hooks.state"]
            .as_object()
            .expect("hooks.state");
        assert_eq!(state.len(), 1, "only SkyeLab's hook is trusted: {state:?}");
    }
}

#[test]
fn a_codex_that_doesnt_list_skyelabs_enabled_hook_never_opens_the_thread() {
    for marker in [
        ".fake-hooks-none",
        ".fake-hooks-account-only",
        ".fake-hooks-disabled",
    ] {
        let f = bound();
        std::fs::write(f.dir.join(marker), "").expect("marker");
        let (events, reports) = first_turn(&f, Mode::Bypass);
        assert!(
            !events.iter().any(|e| matches!(e, Event::Init { .. })),
            "{marker}: {events:?}"
        );
        assert!(request(&reports, "thread/start").is_none(), "{marker}");
        let Some(Event::Result {
            is_error: true,
            result: Some(why),
            ..
        }) = events.last()
        else {
            panic!("{marker}: a failed Result: {events:?}");
        };
        assert!(why.contains("hidden-character check"), "{why}");
    }
}
