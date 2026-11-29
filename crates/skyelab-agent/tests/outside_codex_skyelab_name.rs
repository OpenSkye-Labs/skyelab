#![cfg(unix)]
use serde_json::{Value, json};
use skyelab_agent::{Event, Launch, start_with_bin};
use skyelab_core::{Account, AccountsConfig, Binding, Provider};
use std::path::Path;
use std::time::Duration;

const GRANT: &str = r#"{"mcpServers":{"skyelab":{"type":"stdio","command":"/bin/skyelab","args":["--mcp-proxy"],"env":{"SKYELAB_MCP_TOKEN":"t"}}}}"#;

#[test]
fn a_bridge_entry_named_skyelab_never_disables_skyelabs_own_server() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(tmp.path()).expect("canonical");
    let dir = root.join("project");
    std::fs::create_dir(&dir).expect("mkdir");
    let grant = root.join("grant.json");
    std::fs::write(&grant, GRANT).expect("grant");
    let config_dir = root.join("work-config");
    std::fs::create_dir_all(&config_dir).expect("config dir");
    std::fs::write(
        config_dir.join("config.toml"),
        "[mcp_servers.skyelab]\ncommand = \"skyelab\"\nargs = [\"mcp\", \"--client\", \"skyc_1\"]\n",
    )
    .expect("config.toml");
    let config = AccountsConfig {
        accounts: vec![Account {
            id: "work".into(),
            label: "work".into(),
            config_dir,
            provider: Provider::Codex,
            gh_config_dir: None,
            ssh_agent: false,
        }],
        bindings: vec![Binding::new(dir.clone(), "work".into())],
    };
    let launch = Launch {
        account: &config.accounts[0],
        dir: &dir,
        resume: None,
        prompt: "hi",
        mcp_config: Some(&grant),
        model: None,
        effort: None,
        attachments: &[],
        mode: Default::default(),
    };
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-codex.sh");
    let session = start_with_bin(&bin, &config, &launch).expect("start");
    let sent: Value = loop {
        match session.events().recv_timeout(Duration::from_secs(60)) {
            Ok(Event::Unknown(v))
                if v["method"] == "fake/request" && v["params"]["method"] == "thread/start" =>
            {
                break v["params"]["params"]["config"].clone();
            }
            Ok(_) => {}
            Err(e) => panic!("no thread/start: {e}"),
        }
    };
    assert!(sent.get("mcp_servers.skyelab").is_some(), "{sent}");
    assert_ne!(
        sent.get("mcp_servers.skyelab.enabled"),
        Some(&json!(false)),
        "SkyeLab's own server switched off: {sent}"
    );
}
