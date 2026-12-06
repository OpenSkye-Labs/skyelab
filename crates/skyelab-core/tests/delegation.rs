//! The delegation rule: a delegated thread runs under the caller's own account, in any folder where that may run.

use skyelab_core::delegation::{MAX_CHILDREN, MAX_DEPTH, check_limits};
use skyelab_core::{Account, AccountsConfig, Binding};
use std::path::{Path, PathBuf};

struct Fixture {
    _tmp: tempfile::TempDir,
    config: AccountsConfig,
    work_a: PathBuf,
    work_b: PathBuf,
    personal: PathBuf,
    unbound: PathBuf,
}

fn fixture() -> Fixture {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(tmp.path()).expect("canonicalize");
    let dir = |name: &str| {
        let d = root.join(name);
        std::fs::create_dir_all(&d).expect("mkdir");
        d
    };
    let (work_a, work_b, personal, unbound) = (
        dir("work-a"),
        dir("work-b"),
        dir("personal"),
        dir("unbound"),
    );
    let mut config = AccountsConfig::default();
    for (id, label) in [("work", "Work"), ("me", "Personal")] {
        config
            .add_account(Account {
                id: id.into(),
                label: label.into(),
                config_dir: root.join(format!(".claude-{id}")),
                provider: Default::default(),
                gh_config_dir: None,
                ssh_agent: false,
            })
            .expect("account");
    }
    for (d, id) in [(&work_a, "work"), (&work_b, "work"), (&personal, "me")] {
        config
            .add_binding(Binding::new(d.clone(), id.into()))
            .expect("bind");
    }
    Fixture {
        _tmp: tmp,
        config,
        work_a,
        work_b,
        personal,
        unbound,
    }
}

#[test]
fn same_account_target_is_allowed_under_that_account() {
    let f = fixture();
    let account = f
        .config
        .delegation_account("work", &f.work_b)
        .expect("same account is allowed");
    assert_eq!(account.id, "work");
    assert_eq!(
        f.config
            .delegation_account("work", &f.work_a)
            .expect("own project")
            .id,
        "work"
    );
}

/// The personal folder with "work" turned off for it.
fn work_off_in_personal(f: &Fixture) -> AccountsConfig {
    let mut c = f.config.clone();
    let b = (c.bindings.iter_mut())
        .find(|b| b.path == f.personal)
        .expect("personal binding");
    b.disabled = vec!["work".into()];
    c
}

#[test]
fn a_child_runs_under_the_callers_account_in_another_accounts_project() {
    let f = fixture();
    let a = (f.config.delegation_account("work", &f.personal))
        .expect("allowed: me is only personal's default");
    assert_eq!(
        a.id, "work",
        "the child runs under the caller's account, never the folder's default"
    );
    let err = work_off_in_personal(&f)
        .delegation_account("work", &f.personal)
        .expect_err("work is turned off there");
    assert!(err.contains("work") && err.contains("turned off"), "{err}");
}

#[test]
fn an_unbound_target_runs_under_the_callers_account() {
    let f = fixture();
    let a = (f.config.delegation_account("work", &f.unbound))
        .expect("unbound folders allow every account");
    assert_eq!(a.id, "work");
    assert!(
        f.config
            .delegation_account("work", Path::new("relative"))
            .is_err()
    );
}

#[test]
fn an_unknown_caller_account_is_refused() {
    let f = fixture();
    assert!(f.config.delegation_account("", &f.work_a).is_err());
    assert!(f.config.delegation_account("ghost", &f.work_a).is_err());
}

#[test]
fn depth_and_children_limits() {
    assert_eq!(MAX_DEPTH, 2);
    assert_eq!(MAX_CHILDREN, 4);
    check_limits(0, 0).expect("a user thread may delegate");
    check_limits(MAX_DEPTH - 1, MAX_CHILDREN - 1).expect("just under both limits");
    let err = check_limits(MAX_DEPTH, 0).expect_err("too deep");
    assert!(err.contains("depth"), "{err}");
    let err = check_limits(0, MAX_CHILDREN).expect_err("too many children");
    assert!(err.contains("children"), "{err}");
    assert!(check_limits(MAX_DEPTH + 5, MAX_CHILDREN + 5).is_err());
}

/// Driving (status, read, wait, send) needs the thread recorded under the caller's account AND its project still
/// bound to that account.
#[test]
fn drive_needs_the_callers_account_on_the_thread_and_allowed_in_its_project() {
    let f = fixture();
    f.config
        .check_drive("work", "work", &f.work_b)
        .expect("same account thread in a same account project");
    let err = f
        .config
        .check_drive("work", "me", &f.personal)
        .expect_err("another account's thread");
    assert!(err.contains("me"), "{err}");
    f.config
        .check_drive("work", "me", &f.work_a)
        .expect_err("recorded under another account, even in a work project");
    f.config
        .check_drive("work", "work", &f.personal)
        .expect("a work thread in a project whose default is me");
    work_off_in_personal(&f)
        .check_drive("work", "work", &f.personal)
        .expect_err("work turned off for that project now");
    f.config
        .check_drive("work", "work", &f.unbound)
        .expect("an unbound project allows every account");
}
