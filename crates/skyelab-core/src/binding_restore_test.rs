//! Acceptance (#40): undoing a removed binding puts back the exact binding (its confirmed snapshot too), at its old
//! place, and refuses when the path or its folder was bound again or the account is gone.

use super::*;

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

struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
    config: AccountsConfig,
}

/// `root/a`, `root/b`, `root/c` bound to `acme` in that order.
fn fixture() -> Fixture {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(dir.path()).expect("canon");
    let mut config = AccountsConfig {
        accounts: vec![account("acme"), account("other")],
        ..Default::default()
    };
    for name in ["a", "b", "c"] {
        std::fs::create_dir_all(root.join(name)).expect("mkdir");
        config
            .add_binding(Binding::new(root.join(name), "acme".into()))
            .expect("bind");
    }
    Fixture {
        _dir: dir,
        root,
        config,
    }
}

fn take(config: &mut AccountsConfig, path: &Path) -> (usize, Binding) {
    let at = config
        .bindings
        .iter()
        .position(|b| b.path == path)
        .expect("bound");
    let b = config.bindings[at].clone();
    config.remove_binding(path).expect("remove");
    (at, b)
}

#[test]
fn restore_puts_the_same_binding_back_in_its_place() {
    let mut f = fixture();
    let before = f.config.bindings.clone();
    let (at, b) = take(&mut f.config, &f.root.join("b"));
    f.config.restore_binding(at, b).expect("restore");
    assert_eq!(f.config.bindings, before);
}

#[cfg(unix)]
#[test]
fn restore_keeps_a_stale_binding_stale() {
    let mut f = fixture();
    // `b` becomes a link to `c`'s sibling: the confirmed snapshot no longer matches.
    let b = f.root.join("b");
    let elsewhere = f.root.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).expect("mkdir");
    std::fs::remove_dir(&b).expect("rm");
    std::os::unix::fs::symlink(&elsewhere, &b).expect("link");
    let (at, removed) = take(&mut f.config, &b);
    assert!(removed.is_stale(), "precondition");
    f.config
        .restore_binding(at, removed.clone())
        .expect("restore");
    let back = &f.config.bindings[at];
    assert_eq!(back, &removed, "no fresh snapshot");
    assert!(back.is_stale(), "undo never re-confirms");
}

#[test]
fn restore_refuses_a_path_bound_again() {
    let mut f = fixture();
    let a = f.root.join("a");
    let (at, b) = take(&mut f.config, &a);
    f.config
        .add_binding(Binding::new(a.clone(), "other".into()))
        .expect("bound again");
    let err = f.config.restore_binding(at, b).expect_err("refused");
    assert!(format!("{err:#}").contains("already bound"), "{err:#}");
    assert_eq!(
        f.config.default_for(&a).map(|x| x.id.as_str()),
        Some("other")
    );
}

#[cfg(unix)]
#[test]
fn restore_refuses_when_another_binding_claims_its_folder() {
    let mut f = fixture();
    let a = f.root.join("a");
    let (at, b) = take(&mut f.config, &a);
    // A link to `a` bound since: binding `a` again would put two bindings on one folder.
    let link = f.root.join("link-to-a");
    std::os::unix::fs::symlink(&a, &link).expect("link");
    f.config
        .add_binding(Binding::new(link, "other".into()))
        .expect("bind link");
    let before = f.config.bindings.clone();
    assert!(f.config.restore_binding(at, b).is_err());
    assert_eq!(f.config.bindings, before, "nothing changed");
}

#[test]
fn restore_refuses_a_removed_account() {
    let mut f = fixture();
    let (at, mut b) = take(&mut f.config, &f.root.join("c"));
    b.account = "gone".into();
    let err = f.config.restore_binding(at, b).expect_err("refused");
    assert!(format!("{err:#}").contains("unknown account"), "{err:#}");
}

#[test]
fn restore_past_the_end_appends() {
    let mut f = fixture();
    let (_, b) = take(&mut f.config, &f.root.join("c"));
    f.config
        .remove_binding(&f.root.join("b"))
        .expect("remove b");
    f.config.restore_binding(5, b.clone()).expect("restore");
    assert_eq!(f.config.bindings.last(), Some(&b));
}
