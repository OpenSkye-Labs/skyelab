#![cfg(unix)]
use serde_json::json;
use skyelab_agent::{Event, Launch, start_with_bin};
use skyelab_core::{Account, AccountsConfig, Binding, Provider};
use std::path::Path;
use std::time::Duration;

#[test]
fn codex_without_a_grant_still_switches_off_skyelab_mcp_entries() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(tmp.path()).expect("canonical");
    let dir = root.join("project");
    std::fs::create_dir(&dir).expect("mkdir");
    let home = root.join("codex-home");
    std::fs::create_dir_all(&home).expect("home");
    std::fs::write(
        home.join("config.toml"),
        "[mcp_servers.tools]\ncommand = \"/usr/local/bin/skyelab\"\nargs = [\"mcp\", \"--client\", \"skyc_0123456789abcdef\"]\n",
    )
    .expect("config.toml");
    let config = AccountsConfig {
        accounts: vec![Account {
            id: "me".into(),
            label: "me".into(),
            config_dir: home,
            provider: Provider::Codex,
            gh_config_dir: None,
            ssh_agent: false,
        }],
        bindings: vec![Binding::new(dir.clone(), "me".into())],
    };
    let launch = Launch {
        account: &config.accounts[0],
        dir: &dir,
        resume: None,
        prompt: "hi",
        mcp_config: None,
        model: None,
        effort: None,
        attachments: &[],
        mode: Default::default(),
    };
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-codex.sh");
    let session = start_with_bin(&bin, &config, &launch).expect("start");
    let sent = loop {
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
    assert_eq!(
        sent["mcp_servers.tools.enabled"],
        json!(false),
        "BRIDGE ENTRY LOADS WITHOUT A GRANT: {sent}"
    );
}
