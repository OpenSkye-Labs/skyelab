//! Acceptance (criteria 10–12): the preview binds nothing without a pick and hides nothing (scripts named, missing
//! folders refused); a binding changed on disk after the preview keeps that folder out; a big import reads, plans and
//! writes off the UI thread, reports progress to the end, and stops between batches when asked.

use super::import_t3::job::write;
use super::import_t3_rig::{T3, fx, import, open_dialog, t3};
use super::manage_harness::{Rig, rig};
use super::onboarding::OnboardingEvent;
use super::threads_test::wait_until;
use crate::ui::test_support::snapshots;
use gpui::TestAppContext;
use skyelab_core::{Account, AccountsConfig, Binding};
use skyelab_store::Store;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// `alpha` ran on acme's instance (suggested acme), `beta` on another (no suggestion), `gone` has no folder.
fn three_projects(rig: &Rig) -> T3 {
    let t = t3(&rig.f.account_dir);
    let (alpha, beta) = (t.folder("alpha"), t.folder("beta"));
    fx::project(
        &t.db,
        "p-a",
        "alpha",
        &alpha,
        r#"[{"id":"s","name":"Setup","command":"make deps","icon":"configure","runOnWorktreeCreate":true}]"#,
    );
    fx::project(&t.db, "p-b", "beta", &beta, "[]");
    fx::project(&t.db, "p-g", "gone", &t.home.join("gone"), "[]");
    fx::thread(&t.db, "a1", "p-a", "a1", ("claude-acme", "claudeAgent"), None, false);
    fx::thread(&t.db, "b1", "p-b", "b1", ("claude-other", "claudeAgent"), None, false);
    fx::thread(&t.db, "g1", "p-g", "g1", ("claude-acme", "claudeAgent"), None, false);
    t
}

fn project_at(rig: &Rig, dir: &Path) -> bool {
    rig.f
        .store
        .lock()
        .expect("lock")
        .list_projects()
        .expect("projects")
        .iter()
        .any(|p| p.path == dir)
}

#[gpui::test]
fn nothing_is_bound_without_a_pick_and_nothing_is_hidden(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx);
    let file = rig.f.accounts_path.clone();
    cx.update(|_, cx| cx.set_global(super::AccountsFile(file)));
    let t = three_projects(&rig);
    let (alpha, beta) = (t.home.join("alpha"), t.home.join("beta"));
    let before = AccountsConfig::load(&rig.f.accounts_path).expect("load");

    let view = open_dialog(&rig, &t, cx); // from the palette action
    cx.run_until_parked();
    view.read_with(cx, |v, _| {
        assert_eq!(v.plans[0].account.as_deref(), Some("acme"));
        assert_eq!(v.plans[1].account, None, "no default account");
        assert_eq!(v.checked, vec![false, false, false], "nothing ticked by itself");
        assert_eq!(v.exists, vec![true, true, false]);
    });
    let rows = cx.update(|window, _| snapshots(window));
    let alpha_row = rows
        .iter()
        .find(|s| s.role() == Some(gpui::Role::CheckBox) && s.label() == Some("alpha"))
        .expect("alpha's row");
    let about = alpha_row.description().unwrap_or_default();
    assert!(about.contains("Setup: make deps (runs in each new worktree)"), "{about}");

    view.update(cx, |v, cx| v.toggle(0, cx));
    view.update(cx, |v, cx| v.toggle(2, cx));
    view.read_with(cx, |v, _| assert!(!v.checked[2], "a missing folder can't be ticked"));
    view.update(cx, |v, cx| v.toggle(1, cx));
    view.read_with(cx, |v, _| assert!(v.choices().is_none(), "Import waits for beta's account"));
    view.update(cx, |v, cx| v.toggle(1, cx));
    view.read_with(cx, |v, _| assert_eq!(v.choices().map(|c| c.len()), Some(1)));

    import(&view, cx);
    let after = AccountsConfig::load(&rig.f.accounts_path).expect("load");
    assert_eq!(after.bindings.len(), before.bindings.len() + 1, "exactly one new binding");
    assert_eq!(after.default_for(&alpha).map(|a| a.id.as_str()), Some("acme"));
    assert_eq!(after.accounts, before.accounts, "accounts untouched");
    let new = after.bindings.iter().find(|b| b.path == alpha).expect("alpha's binding");
    assert_eq!(new.resolved(), Some(alpha.as_path()), "bound to the folder the preview showed");
    assert!(after.default_for(&beta).is_none());
    assert!(project_at(&rig, &alpha));
    assert!(!project_at(&rig, &beta), "an unchecked project writes nothing");

    // The onboarding card's Review opens the same dialog.
    cx.update(crate::ui::close_dialog);
    rig.ws.update(cx, |ws, _| ws.t3.dialog = None);
    let setup = rig.ws.read_with(cx, |ws, cx| ws.welcome.read(cx).setup.clone());
    setup.update(cx, |_, cx| cx.emit(OnboardingEvent::ImportT3));
    let ws = rig.ws.clone();
    wait_until(cx, "the onboarding card opened the dialog", |cx| {
        ws.read_with(cx, |ws, _| ws.t3.dialog.is_some())
    });
}

#[gpui::test]
fn a_binding_changed_after_the_preview_keeps_that_folder_out(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx);
    let file = rig.f.accounts_path.clone();
    cx.update(|_, cx| cx.set_global(super::AccountsFile(file)));
    let t = three_projects(&rig);
    let alpha = t.home.join("alpha");
    let view = open_dialog(&rig, &t, cx);
    cx.run_until_parked();
    view.update(cx, |v, cx| v.toggle(0, cx));

    // Meanwhile accounts.toml binds alpha to another account.
    let mut config = AccountsConfig::load(&rig.f.accounts_path).expect("load");
    config
        .add_account(Account {
            id: "other".into(),
            label: "Personal".into(),
            config_dir: t.home.join("other"),
            gh_config_dir: None,
            ssh_agent: false,
            provider: Default::default(),
        })
        .expect("account");
    config
        .add_binding(Binding::new(alpha.clone(), "other".into()))
        .expect("bind");
    config.save(&rig.f.accounts_path).expect("save");

    let text = import(&view, cx);
    assert!(text.contains("alpha was left out: it is now bound to Personal"), "{text}");
    assert!(!project_at(&rig, &alpha));
    let now = AccountsConfig::load(&rig.f.accounts_path).expect("load");
    assert_eq!(now.default_for(&alpha).map(|a| a.id.as_str()), Some("other"));
}

/// `n` threads with no messages in the rig's own (bound) project, written in one transaction.
fn many_threads(rig: &Rig, n: usize) -> T3 {
    let t = t3(&rig.f.account_dir);
    fx::project(&t.db, "p", "demo", &rig.f.project_dir, "[]");
    t.db.execute_batch("BEGIN").expect("begin");
    for i in 0..n {
        let id = format!("t{i}");
        fx::thread(&t.db, &id, "p", &id, ("claude-acme", "claudeAgent"), None, false);
    }
    t.db.execute_batch("COMMIT").expect("commit");
    t
}

#[gpui::test]
fn a_big_import_stays_off_the_ui_thread(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx);
    let file = rig.f.accounts_path.clone();
    cx.update(|_, cx| cx.set_global(super::AccountsFile(file)));
    let t = many_threads(&rig, 3000);
    let beta = t.folder("beta");
    fx::project(&t.db, "p-b", "beta", &beta, "[]");

    let view = open_dialog(&rig, &t, cx);
    view.update(cx, |v, cx| v.pick(1, "acme", cx)); // a picker change plans again
    cx.run_until_parked();
    view.update(cx, |v, cx| {
        v.toggle(1, cx);
        v.toggle(0, cx);
    });
    view.read_with(cx, |v, _| assert_eq!(v.checked, vec![true, false], "only the 3,000 go in"));
    let text = super::import_t3_rig::import(&view, cx);
    view.read_with(cx, |v, _| {
        assert_eq!(v.last_progress, (3000, 3000));
        let steps: Vec<_> = v.off_main.iter().map(|(s, _)| *s).collect();
        assert_eq!(steps, vec!["read", "plan", "write"]);
        assert!(v.off_main.iter().all(|(_, off)| *off), "{:?}", v.off_main);
    });
    assert!(text.contains("3000 as history only"), "{text}");
    assert!(rig.notices(cx).iter().any(|n| n == &text));
}

#[gpui::test]
fn stop_ends_the_import_between_batches(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx);
    let t = many_threads(&rig, 3000);
    let view = open_dialog(&rig, &t, cx);
    // Stop in the dialog sets the job's flag.
    view.update(cx, |v, _| v.stop());
    view.read_with(cx, |v, _| assert!(v.cancel.load(Ordering::Relaxed)));

    let snap = skyelab_agent::import::t3::read(&t.paths.state, &t.paths.scratch).expect("read");
    let config = AccountsConfig::load(&rig.f.accounts_path).expect("load");
    let store: super::SharedStore = Arc::new(Mutex::new(Store::open_in_memory().expect("store")));
    let cancel = AtomicBool::new(false);
    let accepted = [super::import_t3::job::Choice {
        project: "p".into(),
        dir: rig.f.project_dir.clone(),
        account: "acme".into(),
        locked: true,
    }];
    let out = write(&store, &snap, &config, &t.home, &accepted, &cancel, &|done, _| {
        if done > 0 {
            cancel.store(true, Ordering::Relaxed); // Stop pressed after the first batch's report
        }
    })
    .expect("writes");
    assert!(out.cancelled);
    let written = out.read_only;
    assert!(written > 0 && written < 3000 && written.is_multiple_of(200), "{out:?}");
    let stored = store.lock().expect("lock").t3_thread_count().expect("count");
    assert_eq!(stored, written as i64, "nothing more after it stopped");
}
