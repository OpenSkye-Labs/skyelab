#![cfg(unix)]
//! Proof: repo hooks must stay off while another account may run agents in the repo.

use skyelab_core::{Account, AccountsConfig, Binding};

fn account(id: &str) -> Account {
    Account {
        id: id.into(),
        label: id.into(),
        config_dir: format!("/home/me/.{id}").into(),
        provider: Default::default(),
        gh_config_dir: None,
        ssh_agent: false,
    }
}

#[test]
fn hooks_stay_off_while_another_account_may_run_in_the_repo() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(tmp.path()).expect("canonicalize");
    let mut c = AccountsConfig::default();
    c.add_account(account("work")).expect("work");
    c.add_account(account("me")).expect("me");
    c.add_binding(Binding::new(root.clone(), "work".into()))
        .expect("bind");
    let me = c
        .accounts
        .iter()
        .find(|a| a.id == "me")
        .expect("me")
        .clone();
    c.check_use(&root, &me)
        .expect("precondition: me may run agents in work's project");
    assert!(
        !c.repo_hooks_allowed(&root, std::slice::from_ref(&root)),
        "HOOKS_ALLOWED_WHILE_ANOTHER_ACCOUNT_MAY_WRITE_THEM"
    );
}
