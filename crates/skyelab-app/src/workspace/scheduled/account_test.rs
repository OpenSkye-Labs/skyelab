//! Acceptance 3: a run uses the account the task was saved under, while that account may still run in the folder.
//! Turned off there, removed or unreadable: no thread, and the task pauses with the reason. A new project default
//! doesn't move it.

use super::super::threads_test::wait_until;
use super::test_util::{HOUR, NOW, Rig, open, read, rebind, rig, runs, task, tick};
use gpui::TestAppContext;
use skyelab_core::AccountsConfig;

#[gpui::test]
fn a_due_task_runs_under_the_saved_account(cx: &mut TestAppContext) {
    let rig = rig(true);
    let t = task(&rig, "every 1h", NOW - 1);
    let (_ws, cx) = open(&rig, cx);
    tick(cx);
    wait_until(cx, "the scheduled thread's row", |_| {
        runs(&rig, t.id).len() == 1
    });
    let run = &runs(&rig, t.id)[0];
    assert_eq!(run.account_id, "acme");
    let after = read(&rig.f.store, t.id);
    assert_eq!(after.last_status.as_deref(), Some("started"));
    assert_eq!(after.next_run_at, Some(NOW - 1 + HOUR), "keeps its beat");
    assert!(after.enabled);
}

/// The folder's default moves to `home` and, when `off`, acme is turned off there.
fn move_default(rig: &Rig, off: bool) {
    rebind(rig, Some("home"));
    if off {
        let mut config = AccountsConfig::load(&rig.f.accounts_path).expect("load");
        let b = (config.bindings.iter_mut())
            .find(|b| b.path == rig.f.project_dir)
            .expect("the folder's binding");
        b.disabled = vec!["acme".into()];
        config.save(&rig.f.accounts_path).expect("save");
    }
}

fn paused_with(change: impl Fn(&Rig), cx: &mut TestAppContext) -> String {
    let rig = rig(true);
    let t = task(&rig, "every 1h", NOW - 1);
    let (_ws, cx) = open(&rig, cx);
    // The workspace loaded "acme" at open; the change lands on disk after that, as an edit elsewhere would.
    change(&rig);
    tick(cx);
    cx.run_until_parked();
    assert!(runs(&rig, t.id).is_empty(), "no thread started");
    let after = read(&rig.f.store, t.id);
    assert!(!after.enabled, "the task paused");
    assert_eq!(after.last_status.as_deref(), Some("paused"));
    // Paused, it doesn't run again on the next tick either.
    tick(cx);
    cx.run_until_parked();
    assert!(runs(&rig, t.id).is_empty());
    after.last_error.expect("a reason")
}

#[gpui::test]
fn an_account_turned_off_for_the_folder_pauses_the_task(cx: &mut TestAppContext) {
    let why = paused_with(|rig| move_default(rig, true), cx);
    assert!(why.contains("account 'acme' is turned off"), "{why}");
}

#[gpui::test]
fn an_unreadable_accounts_file_pauses_the_task(cx: &mut TestAppContext) {
    let why = paused_with(
        |rig| std::fs::write(&rig.f.accounts_path, "not = [toml").expect("write"),
        cx,
    );
    assert!(why.contains("acme"), "{why}");
}

fn runs_under_acme(change: impl Fn(&Rig), cx: &mut TestAppContext) {
    let rig = rig(true);
    let t = task(&rig, "every 1h", NOW - 1);
    let (_ws, cx) = open(&rig, cx);
    change(&rig);
    tick(cx);
    wait_until(cx, "the scheduled thread's row", |_| {
        runs(&rig, t.id).len() == 1
    });
    assert_eq!(runs(&rig, t.id)[0].account_id, "acme");
}

#[gpui::test]
fn a_new_project_default_keeps_the_task_on_its_saved_account(cx: &mut TestAppContext) {
    runs_under_acme(|rig| move_default(rig, false), cx);
}

#[gpui::test]
fn an_unbound_folder_keeps_the_task_on_its_saved_account(cx: &mut TestAppContext) {
    runs_under_acme(|rig| rebind(rig, None), cx);
}
