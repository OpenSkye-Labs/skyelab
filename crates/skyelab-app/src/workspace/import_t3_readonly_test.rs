//! Acceptance (criterion 9): a T3 thread that ran under another account comes in as history only, and nothing
//! continues it: not a send, a remote send, a fork, a handoff or a side chat.

use crate::workspace::thread_extras::fork::ForkThread;
use crate::workspace::thread_extras::handoff::HandOffThread;
use super::import_t3_rig::{fx, import, open_dialog, t3};
use super::manage_harness::rig;
use super::threads_test::resume::{env_reports, send_text};
use gpui::TestAppContext;

const RAN_UNDER: &str = "ran under T3 instance claude-other";

#[gpui::test]
fn a_history_only_thread_is_never_continued(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx);
    let f = &rig.f;
    let file = f.accounts_path.clone();
    cx.update(|_, cx| cx.set_global(super::AccountsFile(file)));
    let t = t3(&f.account_dir);
    let other = t.folder("other");
    fx::project(&t.db, "p", "demo", &f.project_dir, "[]");
    let id = "0b9d6f9e-2222-4c4c-8a8a-000000000002";
    fx::thread(&t.db, "t1", "p", "Elsewhere", ("claude-other", "claudeAgent"), Some(id), false);
    fx::message(&t.db, "m1", "t1", "user", "hello", "2026-11-03T09:00:01.000Z");
    fx::message(&t.db, "m2", "t1", "assistant", "hi", "2026-11-03T09:00:02.000Z");
    // Its session is even in acme's dir: only the account it ran under keeps it from continuing.
    fx::claude_session(&f.account_dir, &f.project_dir, id);
    fx::claude_session(&other, &f.project_dir, id);

    let view = open_dialog(&rig, &t, cx);
    view.update(cx, |v, cx| v.toggle(0, cx));
    import(&view, cx);
    cx.update(crate::ui::close_dialog);
    let count = || f.store.lock().expect("lock").list_threads(rig.project).expect("threads").len();
    let row = {
        let s = f.store.lock().expect("lock");
        s.list_threads(rig.project)
            .expect("threads")
            .into_iter()
            .find(|r| r.title == "Elsewhere")
            .expect("imported thread")
    };
    assert_eq!(row.agent_session_id, None);
    let before = count();

    // Its sidebar row names the account it ran under, never the folder's.
    let ws = rig.ws.clone();
    let ran_under = move |cx: &mut gpui::VisualTestContext| {
        ws.read_with(cx, |ws, cx| {
            ws.sidebar
                .read(cx)
                .sections
                .iter()
                .flat_map(|s| &s.items)
                .find(|i| i.label.as_ref() == "Elsewhere")
                .and_then(|i| match i.account.as_ref() {
                    Some(super::panels::RowAccount::Bound(a)) => Some(a.label.clone()),
                    _ => None,
                })
        })
    };
    super::threads_test::wait_until(cx, "the imported row", |cx| ran_under(cx).is_some());
    assert_eq!(ran_under(cx).as_deref(), Some("T3 instance claude-other"));

    let tab = rig.open(row.id, cx);
    tab.read_with(cx, |v, _| {
        assert!(v.read_only);
        let why = v.resume_refused.as_ref().map(|s| s.to_string()).unwrap_or_default();
        assert!(why.contains(RAN_UNDER), "{why}");
        assert!(v.side_refusal().is_some_and(|w| w.contains(RAN_UNDER)));
    });
    send_text(&tab, "go on", cx);
    let remote = tab.update_in(cx, |v, window, cx| v.submit_remote("go on", window, cx));
    assert!(remote.as_ref().is_err_and(|w| w.contains(RAN_UNDER)), "{remote:?}");

    cx.dispatch_action(ForkThread { id: row.id, turns: 1 });
    cx.run_until_parked();
    cx.dispatch_action(HandOffThread {
        id: row.id,
        to: skyelab_core::Provider::Codex,
    });
    cx.run_until_parked();
    let notices = rig.notices(cx);
    assert!(
        notices.iter().any(|n| n.starts_with("Couldn't fork") && n.contains(RAN_UNDER)),
        "{notices:?}"
    );
    assert!(
        notices.iter().any(|n| n.starts_with("Couldn't continue") && n.contains(RAN_UNDER)),
        "{notices:?}"
    );
    let side = {
        let mut s = f.store.lock().expect("lock");
        super::side_chat::create(&mut s, &skyelab_core::AccountsConfig::load(&f.accounts_path).expect("load"), &row, "q")
    };
    assert!(side.is_err_and(|e| e.to_string().contains(RAN_UNDER)));

    assert!(env_reports(&f.store, row.id).is_empty(), "no agent started");
    assert_eq!(count(), before, "no thread was made from it");
    assert_eq!(
        f.store.lock().expect("lock").thread(row.id).expect("read").expect("row").status,
        "stopped"
    );
}
