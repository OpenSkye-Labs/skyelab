//! Acceptance (criterion 8): a T3 thread that ran under the folder's own account, with its session file in that
//! account's dir, continues its session on that account.

use super::import_t3_rig::{SESSION, fx, import, open_dialog, t3};
use super::manage_harness::rig;
use super::threads_test::resume::{env_reports, send_text};
use super::threads_test::wait_until;
use gpui::TestAppContext;

#[gpui::test]
fn an_imported_thread_resumes_on_its_bound_account(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx);
    let f = &rig.f;
    let file = f.accounts_path.clone();
    cx.update(|_, cx| cx.set_global(super::AccountsFile(file)));
    let t = t3(&f.account_dir);
    fx::project(&t.db, "p", "demo", &f.project_dir, "[]");
    fx::thread(&t.db, "t1", "p", "Fix login", ("claude-acme", "claudeAgent"), Some(SESSION), false);
    fx::message(&t.db, "m1", "t1", "user", "Fix the login bug", "2026-11-03T09:00:01.000Z");
    super::import_sessions_test::session(&f.account_dir, &f.project_dir, SESSION);

    let view = open_dialog(&rig, &t, cx);
    view.read_with(cx, |v, _| {
        let p = &v.plans[0];
        assert!(p.locked, "the rig's folder is already bound");
        assert_eq!((p.account.as_deref(), p.read_only()), (Some("acme"), 0));
    });
    view.update(cx, |v, cx| v.toggle(0, cx));
    import(&view, cx);
    cx.update(crate::ui::close_dialog);
    let row = {
        let s = f.store.lock().expect("lock");
        s.list_threads(rig.project)
            .expect("threads")
            .into_iter()
            .find(|r| r.agent_session_id.as_deref() == Some(SESSION))
            .expect("imported thread")
    };
    assert_eq!(row.account_id, "acme");

    let tab = rig.open(row.id, cx);
    send_text(&tab, "go on", cx);
    wait_until(cx, "the resumed agent's env report", |_| {
        !env_reports(&f.store, row.id).is_empty()
    });
    let report = env_reports(&f.store, row.id).remove(0);
    let args = report["args"].as_str().expect("args");
    assert!(args.contains(&format!("--resume {SESSION}")), "{args}");
    assert_eq!(
        report["config_dir"].as_str(),
        f.account_dir.to_str(),
        "CLAUDE_CONFIG_DIR is the bound account's"
    );
}
