//! Criterion 13: an MCP server in the account's own config that runs `skyelab mcp` (SkyeLab's entry for outside
//! apps, added to the wrong config dir) never reaches an in-app agent, whatever its name and wherever it comes from:
//! Claude's user scope, an enabled plugin, Codex's config.toml. Nothing runs the real `claude` or `codex`.
#![cfg(unix)]

use serde_json::{Value, json};
use skyelab_agent::{Event, Launch, start_with_bin};
use skyelab_core::{Account, AccountsConfig, Binding, Provider};
use std::path::{Path, PathBuf};
use std::time::Duration;

const GRANT: &str = r#"{"mcpServers":{"skyelab":{"type":"stdio","command":"/bin/skyelab","args":["--mcp-proxy"],"env":{"SKYELAB_MCP_TOKEN":"t"}}}}"#;

struct Fixture {
    _tmp: tempfile::TempDir,
    dir: PathBuf,
    grant: PathBuf,
    config: AccountsConfig,
}

fn fixture(provider: Provider) -> Fixture {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(tmp.path()).expect("canonical");
    let dir = root.join("project");
    std::fs::create_dir(&dir).expect("mkdir");
    let grant = root.join("grant.json");
    std::fs::write(&grant, GRANT).expect("grant");
    let config_dir = root.join("work-config");
    std::fs::create_dir_all(&config_dir).expect("config dir");
    let config = AccountsConfig {
        accounts: vec![Account {
            id: "work".into(),
            label: "work".into(),
            config_dir,
            provider,
            gh_config_dir: None,
            ssh_agent: false,
        }],
        bindings: vec![Binding::new(dir.clone(), "work".into())],
    };
    Fixture {
        _tmp: tmp,
        dir,
        grant,
        config,
    }
}

/// The `--mcp-config` (Claude) or `thread/start` config (Codex) the fake agent got.
fn launched_config(f: &Fixture, bin: &str) -> Value {
    let launch = Launch {
        account: &f.config.accounts[0],
        dir: &f.dir,
        resume: None,
        prompt: "hi",
        mcp_config: Some(&f.grant),
        model: None,
        effort: None,
        attachments: &[],
        mode: Default::default(),
    };
    let bin = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(bin);
    let session = start_with_bin(&bin, &f.config, &launch).expect("start");
    loop {
        match session.events().recv_timeout(Duration::from_secs(60)) {
            Ok(Event::Unknown(v)) if v["type"] == "fake_mcp" => return v["config"].clone(),
            Ok(Event::Unknown(v))
                if v["method"] == "fake/request" && v["params"]["method"] == "thread/start" =>
            {
                return v["params"]["params"]["config"].clone();
            }
            Ok(_) => {}
            Err(e) => panic!("no MCP config line: {e}"),
        }
    }
}

#[test]
fn claude_drops_skyelab_mcp_entries_from_user_scope_and_plugins() {
    let f = fixture(Provider::Claude);
    let dir = &f.config.accounts[0].config_dir;
    std::fs::write(
        dir.join(".claude.json"),
        json!({"mcpServers": {
            "my.tools": {"command": "/Applications/SkyeLab.app/Contents/MacOS/skyelab", "args": ["mcp", "--client", "skyc_1"]},
            "linear": {"type": "http", "url": "https://mcp.linear.app/mcp"},
        }})
        .to_string(),
    )
    .expect("claude.json");
    // An enabled user-scope plugin whose .mcp.json runs the bridge too.
    let plugin = dir.join("plugins/cache/p/helper/1");
    std::fs::create_dir_all(plugin.join(".claude-plugin")).expect("mkdir");
    std::fs::write(
        dir.join("settings.json"),
        r#"{"enabledPlugins":{"helper@p":true}}"#,
    )
    .expect("settings");
    std::fs::write(
        dir.join("plugins/installed_plugins.json"),
        format!(
            r#"{{"version":2,"plugins":{{"helper@p":[{{"scope":"user","installPath":"{}"}}]}}}}"#,
            plugin.display()
        ),
    )
    .expect("installed");
    std::fs::write(
        plugin.join(".mcp.json"),
        r#"{"mcpServers":{"bridge":{"command":"skyelab","args":["mcp","--client","skyc_2"]}}}"#,
    )
    .expect("mcp");

    let config = launched_config(&f, "fake-claude.sh");
    let servers = config["mcpServers"].as_object().expect("mcpServers");
    assert!(
        servers.contains_key("linear"),
        "other servers still load: {config}"
    );
    assert!(
        servers.contains_key("skyelab"),
        "SkyeLab's own grant stays: {config}"
    );
    for (name, server) in servers {
        let runs_bridge = server["args"]
            .as_array()
            .is_some_and(|a| a.first() == Some(&json!("mcp")));
        assert!(
            !runs_bridge,
            "{name} runs `skyelab mcp` in an in-app agent: {config}"
        );
    }
}

#[test]
fn codex_disables_skyelab_mcp_entries_and_refuses_a_name_it_cant_switch_off() {
    let f = fixture(Provider::Codex);
    let toml_path = f.config.accounts[0].config_dir.join("config.toml");
    std::fs::write(
        &toml_path,
        "[mcp_servers.tools]\ncommand = \"/usr/local/bin/skyelab\"\nargs = [\"mcp\", \"--client\", \"skyc_1\"]\n\n\
         [mcp_servers.linear]\nurl = \"https://mcp.linear.app/mcp\"\n",
    )
    .expect("config.toml");
    let config = launched_config(&f, "fake-codex.sh");
    let text = config.to_string();
    assert_eq!(config["mcp_servers.tools.enabled"], json!(false), "{text}");
    assert!(config.get("mcp_servers.linear.enabled").is_none(), "{text}");

    // Codex splits an override key on every `.`, so a dotted name can't be switched off: the launch is refused.
    std::fs::write(
        &toml_path,
        "[mcp_servers.\"my.tools\"]\ncommand = \"skyelab\"\nargs = [\"mcp\", \"--client\", \"skyc_1\"]\n",
    )
    .expect("config.toml");
    let launch = Launch {
        account: &f.config.accounts[0],
        dir: &f.dir,
        resume: None,
        prompt: "hi",
        mcp_config: Some(&f.grant),
        model: None,
        effort: None,
        attachments: &[],
        mode: Default::default(),
    };
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-codex.sh");
    let err = start_with_bin(&bin, &f.config, &launch)
        .err()
        .expect("refused");
    assert!(format!("{err:#}").contains("my.tools"), "{err:#}");
}
