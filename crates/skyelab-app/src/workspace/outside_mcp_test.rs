//! Criteria 1–3: an outside client through the real bridge: unapproved refused, approved works on the bound
//! account's env, an unbound or other-account project refused.
#![cfg(unix)]

use super::outside_harness::{config_dir_of, open, started, wait_until};
use gpui::TestAppContext;
use serde_json::json;

#[gpui::test]
fn an_outside_client_works_only_once_approved_and_only_in_its_account(cx: &mut TestAppContext) {
    let (o, cx) = open("fake-claude.sh", cx);
    let id = o.connect_app("Claude Code", "work", cx);
    let mut bridge = o.bridge(Some(&id));

    // 1: made but not approved: every call waits, the prompt names the client, nothing starts.
    let (err, text) = bridge.call_in(cx, "list_projects", json!({}));
    assert!(err && text.contains("approval"), "{text}");
    let (err, text) = bridge.call_in(cx, "start_thread",
        json!({"project_id": o.rig.work_a, "prompt": "hi"}),
    );
    assert!(err && text.contains("approval"), "{text}");
    let prompt = o.prompt(cx).expect("an approval prompt");
    assert_eq!(prompt.0, id);
    assert!(prompt.1.contains("Claude Code"), "{prompt:?}");
    let rows = o
        .rig
        .store
        .lock()
        .expect("lock")
        .list_threads(o.rig.work_a)
        .expect("threads");
    assert!(rows.is_empty(), "a thread started before approval");

    // 2: approved for work: only work's projects, and a start runs under work's config dir.
    o.approve(&id, cx);
    let (err, text) = bridge.call_in(cx, "list_projects", json!({}));
    assert!(!err, "{text}");
    assert!(text.contains("work-a") && text.contains("work-b"), "{text}");
    assert!(
        !text.contains("personal") && !text.contains("loose"),
        "{text}"
    );
    let (err, text) = bridge.call_in(cx, "start_thread",
        json!({"project_id": o.rig.work_a, "prompt": "write the docs"}),
    );
    assert!(!err, "{text}");
    let child = started(&text);
    let store = o.rig.store.clone();
    let mut dir = None;
    wait_until(cx, "the agent's env", |_| {
        dir = config_dir_of(&store, child);
        dir.is_some()
    });
    let want = std::fs::canonicalize(o.rig._home.path())
        .expect("home")
        .join(".claude-work");
    assert_eq!(dir.as_deref(), Some(want.to_str().expect("utf-8")));
    let row = store
        .lock()
        .expect("lock")
        .thread(child)
        .expect("read")
        .expect("row");
    assert_eq!(row.account_id, "work");
    assert_ne!(
        row.permission_mode, "bypass",
        "an outside start never gets Full access"
    );

    // 3: unbound and other-account projects are refused, and no row is made.
    let (err, text) = bridge.call_in(cx, "start_thread",
        json!({"project_id": o.rig.unbound, "prompt": "x"}),
    );
    assert!(err && text.contains("never picks"), "{text}");
    let (err, text) = bridge.call_in(cx, "start_thread",
        json!({"project_id": o.rig.personal, "prompt": "x"}),
    );
    assert!(err && text.contains("another account"), "{text}");
    let s = store.lock().expect("lock");
    assert!(s.list_threads(o.rig.unbound).expect("threads").is_empty());
    assert_eq!(
        s.list_threads(o.rig.personal).expect("threads").len(),
        1,
        "only the rig's own thread"
    );
}
