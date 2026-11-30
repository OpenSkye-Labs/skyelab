//! #129: every Claude launch carries one per-launch `--settings` whose PreToolUse hook runs SkyeLab's own executable,
//! by its canonical absolute path (in Full access the hook itself keeps quiet). The account's own settings files are
//! never edited, and the MCP deny list shares the same `--settings`. Nothing runs the real `claude`.
#![cfg(unix)]

use serde_json::Value;
use skyelab_agent::{Event, Launch, Mode, start_with_bin};
use skyelab_core::{Account, AccountsConfig, Binding, Provider};
use std::path::{Path, PathBuf};
use std::time::Duration;

fn fake_claude() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../skyelab-app/tests/fixtures/fake-claude.sh")
}

/// The `--settings` arguments the fake got, parsed, for a launch in `mode`; `own` is the account's own settings.json.
fn launch(mode: Mode, own: &str, claude_json: Option<&str>) -> (Vec<Value>, String) {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(tmp.path()).expect("canonical");
    let dir = root.join("project");
    std::fs::create_dir(&dir).expect("mkdir");
    let config_dir = root.join("alpha-config");
    std::fs::create_dir(&config_dir).expect("config dir");
    std::fs::write(config_dir.join("settings.json"), own).expect("own settings");
    if let Some(text) = claude_json {
        std::fs::write(config_dir.join(".claude.json"), text).expect(".claude.json");
    }
    let grant = root.join("grant.json");
    std::fs::write(
        &grant,
        r#"{"mcpServers":{"skyelab":{"type":"stdio","command":"/bin/skyelab"}}}"#,
    )
    .expect("grant");
    let config = AccountsConfig {
        accounts: vec![Account {
            id: "alpha".into(),
            label: "alpha".into(),
            config_dir: config_dir.clone(),
            provider: Provider::Claude,
            gh_config_dir: None,
            ssh_agent: false,
        }],
        bindings: vec![Binding::new(dir.clone(), "alpha".into())],
    };
    let l = Launch {
        account: &config.accounts[0],
        dir: &dir,
        resume: None,
        prompt: "hi",
        mcp_config: Some(&grant),
        model: None,
        effort: None,
        attachments: &[],
        mode,
    };
    let session = start_with_bin(&fake_claude(), &config, &l).expect("start");
    let env = loop {
        match session.events().recv_timeout(Duration::from_secs(60)) {
            Ok(Event::Unknown(v)) if v["type"] == "fake_env" => break v,
            Ok(_) => {}
            Err(e) => panic!("no fake_env line: {e}"),
        }
    };
    let args = env["argv"].as_array().expect("argv");
    let settings = args
        .iter()
        .enumerate()
        .filter(|(_, a)| *a == "--settings")
        .map(|(i, _)| serde_json::from_str(args[i + 1].as_str().expect("string")).expect("JSON"))
        .collect();
    let after = std::fs::read_to_string(config_dir.join("settings.json")).expect("read back");
    (settings, after)
}

fn hook_command(settings: &Value) -> Option<&str> {
    settings["hooks"]["PreToolUse"][0]["hooks"][0]["command"].as_str()
}

#[test]
fn ask_modes_run_skyelabs_own_executable_before_every_tool_call() {
    let own = r#"{"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"/bin/true"}]}]}}"#;
    let exe = std::fs::canonicalize(std::env::current_exe().expect("exe")).expect("canonical");
    for mode in [Mode::Default, Mode::Plan, Mode::AcceptEdits, Mode::Bypass] {
        let (settings, after) = launch(mode, own, None);
        assert_eq!(settings.len(), 1, "one --settings: {settings:?}");
        let command = hook_command(&settings[0]).unwrap_or_else(|| panic!("NO_HOOK in {mode:?}"));
        assert_eq!(
            command,
            format!("'{}' --pre-tool-hook", exe.display()),
            "{mode:?}"
        );
        assert_eq!(settings[0]["hooks"]["PreToolUse"][0]["matcher"], "*");
        assert_eq!(after, own, "the account's own settings are never edited");
    }
}

#[test]
fn full_access_carries_the_hook_too_so_a_switch_out_of_it_is_covered() {
    let (settings, _) = launch(Mode::Bypass, "{}", None);
    assert_eq!(settings.len(), 1, "{settings:?}");
    assert!(hook_command(&settings[0]).is_some(), "{settings:?}");
}

#[test]
fn the_mcp_deny_list_shares_the_one_settings_argument() {
    let (settings, _) = launch(
        Mode::Default,
        "{}",
        Some(r#"{"mcpServers":{"skyelab__x":{"command":"/bin/x"}}}"#),
    );
    assert_eq!(settings.len(), 1, "{settings:?}");
    assert!(hook_command(&settings[0]).is_some(), "{settings:?}");
    assert_eq!(
        settings[0]["deniedMcpServers"],
        serde_json::json!([{ "serverName": "skyelab__x" }])
    );
}
