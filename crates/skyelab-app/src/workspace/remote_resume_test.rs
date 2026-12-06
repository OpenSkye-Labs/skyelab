//! A remote or delegated message to a stopped thread whose account may no longer run in its folder says why it was
//! refused.
#![cfg(unix)] // the fake agent is a shell script

use super::threads_test::resume::{rebind, reopen, stopped_thread, turn_off};
use super::threads_test::{Fixture, fixture, setup};
use gpui::TestAppContext;
use skyelab_core::AccountsConfig;

fn refused_with(change: fn(&Fixture), says: &str, cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (row, _ws, cx) = stopped_thread(&f, cx);
    change(&f);
    let view = reopen(&f, &row, cx);
    let why = view
        .update_in(cx, |v, window, cx| v.submit_remote("again", window, cx))
        .expect_err("the resume is refused");
    assert!(why.contains(says), "{why}");
    // This text goes to remote clients, which must never learn this machine's paths.
    let folder = f.project_dir.display().to_string();
    assert!(!why.contains(&folder) && !why.contains('/'), "{why}");
    assert!(!why.contains("still starting"), "{why}");
    view.read_with(cx, |v, _| assert!(v.session.is_none(), "nothing started"));
}

#[gpui::test]
fn remote_resume_into_a_rebound_folder_says_so(cx: &mut TestAppContext) {
    refused_with(
        |f| turn_off(f, "acme"),
        "account 'acme' is turned off for",
        cx,
    );
}

#[gpui::test]
fn remote_resume_with_a_removed_account_says_so(cx: &mut TestAppContext) {
    let remove = |f: &Fixture| {
        rebind(f, None);
        let mut config = AccountsConfig::load(&f.accounts_path).expect("load");
        config.remove_account("acme").expect("remove");
        config.save(&f.accounts_path).expect("save");
    };
    refused_with(
        remove,
        "account 'acme' is not in accounts.toml any more",
        cx,
    );
}
