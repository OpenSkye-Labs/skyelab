#![cfg(unix)]
//! Accounts follow T3's model: a thread picks its account, a folder's binding is only the project's default,
//! and a project can turn accounts off. Every launch still runs one account's own isolated env.

use skyelab_core::{Account, AccountsConfig, Binding, Provider};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

fn account(id: &str, provider: Provider) -> Account {
    Account {
        id: id.into(),
        label: id.into(),
        config_dir: format!("/home/me/.{id}").into(),
        provider,
        gh_config_dir: None,
        ssh_agent: false,
    }
}

fn config() -> AccountsConfig {
    let mut c = AccountsConfig::default();
    for a in [
        account("work", Provider::Claude),
        account("me", Provider::Claude),
        account("cx", Provider::Codex),
    ] {
        c.add_account(a).expect("account");
    }
    c
}

fn real_tempdir() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("tempdir");
    let real = std::fs::canonicalize(dir.path()).expect("canonicalize");
    (dir, real)
}

fn ids(list: Vec<&Account>) -> Vec<String> {
    list.into_iter().map(|a| a.id.clone()).collect()
}

fn get<'a>(c: &'a AccountsConfig, id: &str) -> &'a Account {
    c.accounts
        .iter()
        .find(|a| a.id == id)
        .expect("known account")
}

fn bind(c: &mut AccountsConfig, path: &Path, default: &str, disabled: &[&str]) {
    let mut b = Binding::new(path.into(), default.into());
    b.disabled = disabled.iter().map(|s| s.to_string()).collect();
    c.add_binding(b).expect("bind");
}

#[test]
fn an_unbound_folder_has_no_default_but_any_account_may_run_there() {
    let (_tmp, root) = real_tempdir();
    let c = config();
    assert!(c.default_for(&root).is_none(), "no binding: no default");
    for id in ["work", "me", "cx"] {
        c.check_use(&root, get(&c, id))
            .unwrap_or_else(|e| panic!("{id} should be allowed in an unbound folder: {e:#}"));
    }
    assert_eq!(ids(c.allowed_accounts(&root)), ["work", "me", "cx"]);
}

#[test]
fn a_binding_is_the_projects_default_not_a_lock() {
    let (_tmp, root) = real_tempdir();
    let mut c = config();
    bind(&mut c, &root, "work", &[]);
    assert_eq!(
        c.default_for(&root.join("api")).map(|a| a.id.as_str()),
        Some("work")
    );
    c.check_use(&root.join("api"), get(&c, "me"))
        .expect("another account may run in a project whose default is work");
}

#[test]
fn an_account_turned_off_for_a_project_is_refused_there_only() {
    let (_tmp, root) = real_tempdir();
    let project = root.join("acme");
    let other = root.join("other");
    std::fs::create_dir_all(&project).expect("mkdir");
    std::fs::create_dir_all(&other).expect("mkdir");
    let mut c = config();
    bind(&mut c, &project, "work", &["me"]);
    let err = c
        .check_use(&project.join("src"), get(&c, "me"))
        .expect_err("me is turned off for acme");
    assert!(
        format!("{err:#}").contains("me"),
        "the refusal names the account: {err:#}"
    );
    assert_eq!(ids(c.allowed_accounts(&project)), ["work", "cx"]);
    c.check_use(&other, get(&c, "me"))
        .expect("turning me off for acme says nothing about other folders");
}

#[test]
fn off_lists_add_up_down_the_tree() {
    let (_tmp, root) = real_tempdir();
    let outer = root.join("acme");
    let inner = outer.join("api");
    std::fs::create_dir_all(&inner).expect("mkdir");
    let mut c = config();
    bind(&mut c, &outer, "work", &["me"]);
    bind(&mut c, &inner, "cx", &[]);
    assert_eq!(
        c.default_for(&inner).map(|a| a.id.as_str()),
        Some("cx"),
        "deepest default wins"
    );
    assert!(
        c.check_use(&inner.join("src"), get(&c, "me")).is_err(),
        "a nested binding with no off list must not turn me back on under acme"
    );
    assert_eq!(ids(c.allowed_accounts(&inner)), ["work", "cx"]);
}

#[test]
fn a_folder_that_cannot_be_checked_is_refused() {
    let (_tmp, root) = real_tempdir();
    let mut c = config();
    bind(&mut c, &root, "work", &["me"]);
    for dir in [
        Path::new("relative/dir"),
        &root.join("missing/../../escape"),
    ] {
        assert!(
            c.check_use(dir, get(&c, "work")).is_err(),
            "{}: a relative or unresolvable folder is refused, never treated as unbound",
            dir.display()
        );
    }
}

#[test]
fn the_default_account_cannot_be_turned_off() {
    let (_tmp, root) = real_tempdir();
    let mut c = config();
    let mut b = Binding::new(root.clone(), "work".into());
    b.disabled = vec!["work".into()];
    assert!(
        c.add_binding(b).is_err(),
        "a default that is also off is a config error"
    );
}

#[test]
fn turning_off_an_unknown_account_is_a_load_error() {
    let toml = r#"
[[account]]
id = "work"
label = "Work"
config_dir = "/home/me/.work"

[[binding]]
path = "/tmp"
account = "work"
disabled = ["ghost"]
"#;
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("accounts.toml");
    std::fs::write(&path, toml).expect("write");
    assert!(
        AccountsConfig::load(&path).is_err(),
        "unknown id in disabled must not load"
    );
}

#[test]
fn a_launch_with_a_changed_login_is_refused() {
    let (_tmp, root) = real_tempdir();
    let c = config();
    let me = get(&c, "me").clone();
    let changes: [(&str, Account); 4] = [
        (
            "config dir",
            Account {
                config_dir: "/home/me/.elsewhere".into(),
                ..me.clone()
            },
        ),
        (
            "gh dir",
            Account {
                gh_config_dir: Some("/home/me/.gh-other".into()),
                ..me.clone()
            },
        ),
        (
            "provider",
            Account {
                provider: Provider::Codex,
                ..me.clone()
            },
        ),
        (
            "ssh setting",
            Account {
                ssh_agent: true,
                ..me.clone()
            },
        ),
    ];
    for (what, changed) in changes {
        assert!(
            c.check_use(&root, &changed).is_err(),
            "an account whose {what} changed since the launch was prepared is refused"
        );
    }
    let mut renamed = me.clone();
    renamed.label = "Renamed".into();
    c.check_use(&root, &renamed)
        .expect("a new label alone is the same login");
    let stranger = account("nobody", Provider::Claude);
    assert!(
        c.check_use(&root, &stranger).is_err(),
        "an unknown account is refused"
    );
}

#[test]
fn a_stale_binding_refuses_every_account_until_reconfirmed() {
    let (_tmp, root) = real_tempdir();
    let acme = root.join("acme");
    let elsewhere = root.join("elsewhere");
    std::fs::create_dir_all(&acme).expect("mkdir");
    std::fs::create_dir_all(&elsewhere).expect("mkdir");
    let mut c = config();
    bind(&mut c, &acme, "work", &["me"]);
    std::fs::remove_dir_all(&acme).expect("rm");
    symlink(&elsewhere, &acme).expect("symlink");
    assert!(
        c.default_for(&acme).is_none(),
        "a stale binding gives no default"
    );
    for id in ["work", "me", "cx"] {
        assert!(
            c.check_use(&acme, get(&c, id)).is_err(),
            "{id}: a stale binding's off list can't be trusted, so nothing runs until it is re-confirmed"
        );
    }
}
