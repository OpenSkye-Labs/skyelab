//! Acceptance: each account may carry its own `gh` config dir, checked like `config_dir`.

use skyelab_core::{Account, AccountsConfig, Binding};
use std::path::PathBuf;

/// A Unix-style absolute path, on drive C: on Windows so it is absolute there too.
fn abs(p: &str) -> PathBuf {
    if cfg!(windows) && p.starts_with('/') {
        format!("C:{p}").into()
    } else {
        p.into()
    }
}

fn acct(id: &str, gh: Option<&str>) -> Account {
    Account {
        id: id.into(),
        label: id.into(),
        config_dir: abs(&format!("/home/me/.claude-{id}")),
        provider: Default::default(),
        gh_config_dir: gh.map(abs),
        ssh_agent: false,
    }
}

/// `work` bound to `account`, in a temp dir that exists (bindings snapshot the real folder).
fn bound(account: Account) -> (tempfile::TempDir, PathBuf, AccountsConfig) {
    let tmp = tempfile::tempdir().expect("tempdir");
    let work = std::fs::canonicalize(tmp.path())
        .expect("canonical")
        .join("work");
    std::fs::create_dir(&work).expect("mkdir");
    let mut c = AccountsConfig::default();
    let id = account.id.clone();
    c.add_account(account).expect("add");
    c.add_binding(Binding::new(work.clone(), id)).expect("bind");
    (tmp, work, c)
}

#[test]
fn relative_gh_dir_is_refused_everywhere() {
    let mut c = AccountsConfig::default();
    let err = c
        .add_account(acct("acme", Some("rel/gh")))
        .expect_err("relative gh dir");
    assert!(format!("{err:#}").contains("acme"), "{err:#}");

    c.add_account(acct("acme", None))
        .expect("no gh dir is fine");
    assert!(c.update_account(acct("acme", Some("rel/gh"))).is_err());

    let tmp = tempfile::tempdir().expect("tempdir");
    let path = tmp.path().join("accounts.toml");
    std::fs::write(
        &path,
        format!(
            "[[account]]\nid = \"acme\"\nlabel = \"A\"\nconfig_dir = {:?}\ngh_config_dir = \"gh\"\n",
            abs("/c").display().to_string()
        ),
    )
    .expect("write");
    assert!(AccountsConfig::load(&path).is_err());

    // Public fields: an unvalidated account still can't launch with a relative gh dir.
    let (_tmp, work, mut c) = bound(acct("acme", Some("/abs/gh")));
    c.accounts[0].gh_config_dir = Some("gh".into());
    assert!(c.launch_env(&work).is_err());
}

#[test]
fn gh_dir_round_trips_and_absent_stays_absent() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let path = tmp.path().join("accounts.toml");
    let mut c = AccountsConfig::default();
    c.add_account(acct("acme", Some("/home/me/.gh-acme")))
        .expect("add");
    c.add_account(acct("personal", None)).expect("add");
    c.save(&path).expect("save");
    let text = std::fs::read_to_string(&path).expect("read");
    assert_eq!(text.matches("gh_config_dir").count(), 1, "{text}");
    assert_eq!(AccountsConfig::load(&path).expect("load"), c);
}

#[test]
fn launch_env_sets_gh_config_dir_only_when_present() {
    let (_tmp, work, c) = bound(acct("acme", Some("/home/me/.gh-acme")));
    let env = c.launch_env(&work).expect("env");
    assert!(env.contains(&("CLAUDE_CONFIG_DIR", abs("/home/me/.claude-acme"))));
    assert!(env.contains(&("GH_CONFIG_DIR", abs("/home/me/.gh-acme"))));

    let (_tmp, work, c) = bound(acct("acme", None));
    let env = c.launch_env(&work).expect("env");
    assert_eq!(env.len(), 1, "{env:?}");
    assert_eq!(env[0].0, "CLAUDE_CONFIG_DIR");
}

#[test]
fn github_config_dir_refuses_without_identity_or_binding() {
    let (_tmp, work, c) = bound(acct("acme", Some("/home/me/.gh-acme")));
    assert_eq!(
        c.github_config_dir(&work.join("sub")).expect("bound"),
        abs("/home/me/.gh-acme")
    );

    let (_tmp, work, c) = bound(acct("acme", None));
    let err = c.github_config_dir(&work).expect_err("no identity");
    let msg = format!("{err:#}");
    // Plain words: never the account's id or a path (#143).
    assert!(
        msg.starts_with(skyelab_core::GITHUB_SIGNED_OUT)
            && !msg.contains("acme")
            && !msg.contains('/'),
        "{msg}"
    );

    let err = c
        .github_config_dir(&abs("/nonexistent/elsewhere"))
        .expect_err("unbound");
    assert!(format!("{err:#}").contains("not bound"), "{err:#}");
}
