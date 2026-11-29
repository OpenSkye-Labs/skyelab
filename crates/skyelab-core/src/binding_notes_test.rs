//! Acceptance (#40): a binding inside another binding of the same account is redundant; one that decides the account
//! of other projects (or binds the home folder) is broad. A nested binding to a different account is an override and
//! gets no note.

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

/// home/work bound to acme; home/work/api (acme) and home/work/fork (other) inside it.
fn fixture() -> (tempfile::TempDir, PathBuf, AccountsConfig) {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = std::fs::canonicalize(dir.path())
        .expect("canon")
        .join("home");
    for d in [
        "work/api",
        "work/fork",
        "work/web",
        "work/docs",
        "work/cli",
        "solo",
    ] {
        std::fs::create_dir_all(home.join(d)).expect("mkdir");
    }
    let mut c = AccountsConfig {
        accounts: vec![account("acme"), account("other")],
        ..Default::default()
    };
    for (path, account) in [
        ("work", "acme"),
        ("work/api", "acme"),
        ("work/fork", "other"),
        ("solo", "acme"),
    ] {
        c.add_binding(Binding::new(home.join(path), account.into()))
            .expect("bind");
    }
    (dir, home, c)
}

fn notes_of(notes: &[(PathBuf, BindingNote)], path: &Path) -> Vec<BindingNote> {
    notes
        .iter()
        .filter(|(p, _)| p == path)
        .map(|(_, n)| n.clone())
        .collect()
}

#[test]
fn same_account_nesting_is_redundant_and_an_override_is_not() {
    let (_d, home, c) = fixture();
    let notes = c.binding_notes(&[], Some(&home));
    assert_eq!(
        notes_of(&notes, &home.join("work/api")),
        [BindingNote::Redundant {
            under: home.join("work")
        }]
    );
    assert_eq!(notes_of(&notes, &home.join("work/fork")), []);
    assert_eq!(notes_of(&notes, &home.join("solo")), []);
}

#[test]
fn a_binding_that_decides_other_projects_is_broad() {
    let (_d, home, c) = fixture();
    let projects: Vec<PathBuf> = [
        "work",
        "work/api",
        "work/fork",
        "work/web",
        "work/docs",
        "solo",
    ]
    .iter()
    .map(|p| home.join(p))
    .collect();
    let notes = c.binding_notes(&projects, Some(&home));
    // api and fork have their own bindings, and `work` itself is the binding's own folder.
    assert_eq!(
        notes_of(&notes, &home.join("work")),
        [BindingNote::Broad {
            home: false,
            projects: vec![home.join("work/web"), home.join("work/docs")],
        }]
    );
    assert_eq!(
        notes_of(&notes, &home.join("solo")),
        [],
        "its only project is itself"
    );
}

#[test]
fn binding_the_home_folder_is_always_broad() {
    let (_d, home, mut c) = fixture();
    c.add_binding(Binding::new(home.clone(), "other".into()))
        .expect("bind home");
    let notes = c.binding_notes(&[], Some(&home));
    assert_eq!(
        notes_of(&notes, &home),
        [BindingNote::Broad {
            home: true,
            projects: vec![]
        }]
    );
}
