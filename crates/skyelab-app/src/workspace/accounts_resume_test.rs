//! A thread runs under its own account, not its folder's: the binding is only the project's default.

use super::threads_test::resume::{env_reports, rebind, reopen, send_text, stopped_thread};
use super::threads_test::*;
use gpui::TestAppContext;
use skyelab_core::{Account, AccountsConfig};

#[gpui::test]
fn a_thread_resumes_under_its_own_account_not_the_folder_default(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (row, _ws, cx) = stopped_thread(&f, cx);
    rebind(&f, Some("other")); // the folder's default is now another account
    let view = reopen(&f, &row, cx);
    send_text(&view, "again", cx);
    wait_until(cx, "the resumed agent's env report", |_| {
        env_reports(&f.store, row.id).len() == 2
    });
    let resumed = &env_reports(&f.store, row.id)[1];
    assert_eq!(
        resumed["config_dir"],
        f.account_dir.to_str().expect("utf-8"),
        "resumed under the thread's own account (acme), not the folder's default"
    );
    assert!(
        resumed["args"].as_str().expect("args").contains("--resume fake-sess-1"),
        "the same session continues"
    );
    view.read_with(cx, |t, _| assert_eq!(t.resume_refused, None));
}

#[gpui::test]
fn an_unbound_folder_starts_a_thread_under_the_first_account(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(false);
    let mut config = AccountsConfig::load(&f.accounts_path).expect("load");
    config
        .add_account(Account {
            id: "other".into(),
            label: "Other Co".into(),
            config_dir: f.account_dir.with_file_name(".claude-other"),
            gh_config_dir: None,
            ssh_agent: false,
            provider: Default::default(),
        })
        .expect("add account");
    config.save(&f.accounts_path).expect("save");
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    type_and_send(&thread, cx);
    wait_done(&thread, cx);
    let id = thread.read_with(cx, |t, _| t.thread.as_ref().expect("a row").id);
    let row = f.store.lock().expect("lock").thread(id).expect("read").expect("row");
    assert_eq!(row.account_id, "acme", "the first account allowed here");
    assert_eq!(
        env_reports(&f.store, id)[0]["config_dir"],
        f.account_dir.to_str().expect("utf-8")
    );
    thread.read_with(cx, |t, _| assert!(!t.needs_binding, "no bind prompt"));
}
