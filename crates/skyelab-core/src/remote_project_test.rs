use super::*;
use crate::{Account, Binding, Provider};

fn account(id: &str) -> Account {
    Account {
        id: id.into(),
        label: id.into(),
        config_dir: std::env::temp_dir().join(format!(".claude-{id}")),
        provider: Provider::Claude,
        gh_config_dir: None,
        ssh_agent: false,
    }
}

#[test]
fn an_unbound_folder_needs_a_known_account_and_never_gets_a_default() {
    let dir = tempfile::tempdir().unwrap();
    let config = AccountsConfig {
        accounts: vec![account("work"), account("home")],
        ..AccountsConfig::default()
    };
    assert_eq!(
        remote_binding(&config, dir.path(), Some("home")),
        Ok("home".into())
    );
    assert!(
        remote_binding(&config, dir.path(), None).is_err(),
        "no default account"
    );
    assert!(
        remote_binding(&config, dir.path(), Some("ghost")).is_err(),
        "unknown id"
    );
    assert!(
        remote_binding(&config, dir.path(), Some("/Users/me/.claude-work")).is_err(),
        "a config dir is no id"
    );
}

#[test]
fn a_bound_folder_keeps_its_account() {
    let dir = tempfile::tempdir().unwrap();
    let sub = dir.path().join("app");
    std::fs::create_dir(&sub).unwrap();
    let mut config = AccountsConfig {
        accounts: vec![account("work"), account("home")],
        ..AccountsConfig::default()
    };
    config
        .add_binding(Binding::new(dir.path().to_owned(), "work".into()))
        .unwrap();
    assert_eq!(remote_binding(&config, &sub, None), Ok("work".into()));
    assert_eq!(
        remote_binding(&config, &sub, Some("work")),
        Ok("work".into())
    );
    assert!(
        remote_binding(&config, &sub, Some("home")).is_err(),
        "a remote device never rebinds"
    );
}
