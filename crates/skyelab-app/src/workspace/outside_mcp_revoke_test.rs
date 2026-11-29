//! Criterion 4: revoke refuses the live bridge and a new one, deletes the token file, and a start queued on the UI
//! thread before the revoke ran makes nothing.
#![cfg(unix)]

use super::outside_harness::open;
use gpui::TestAppContext;
use serde_json::json;

#[gpui::test]
fn revoke_cuts_the_client_and_its_queued_start(cx: &mut TestAppContext) {
    let (o, cx) = open("fake-claude.sh", cx);
    let id = o.connect_app("Codex", "work", cx);
    let token_file = o.data.join("outside").join(format!("{id}.token"));
    assert!(
        token_file.exists(),
        "the Connect step writes the token file"
    );
    let mut bridge = o.bridge(Some(&id));
    o.approve(&id, cx);
    let (err, text) = bridge.call("list_projects", json!({}));
    assert!(!err, "{text}");

    // A start that reaches the UI thread's queue, then a revoke before the UI thread runs it.
    let ws = o.ws.clone();
    let queued = {
        let (runs, data, client) = (o.runs.clone(), o.data.clone(), id.clone());
        let project = o.rig.work_a;
        std::thread::spawn(move || {
            let mut b = super::outside_harness::Outside::bridge_at(&runs, &data, &client);
            b.call(
                "start_thread",
                json!({"project_id": project, "prompt": "late"}),
            )
        })
    };
    // The call is on the queue (the UI thread hasn't been run since).
    super::outside_harness::wait_until_queued(&ws, cx);
    ws.update(cx, |ws, cx| {
        ws.revoke_outside_app(&id, cx).expect("revoked")
    });
    cx.run_until_parked();
    let (err, text) = queued.join().expect("joined");
    assert!(err, "a start queued before the revoke ran: {text}");
    let rows = o
        .rig
        .store
        .lock()
        .expect("lock")
        .list_threads(o.rig.work_a)
        .expect("threads");
    assert!(rows.is_empty(), "a row was made after the revoke");

    // The same live bridge, and a new one, are refused with the revoked text; the token file is gone.
    let (err, text) = bridge.call("list_projects", json!({}));
    assert!(err && text.contains("revoked"), "{text}");
    assert!(!token_file.exists(), "revoke deletes the token file");
    let mut again = o.bridge(Some(&id));
    let (err, text) = again.call("list_projects", json!({}));
    assert!(
        err && (text.contains("revoked") || text.contains("Connected apps")),
        "{text}"
    );
}

#[gpui::test]
fn a_start_past_the_ui_check_makes_nothing_once_revoked(cx: &mut TestAppContext) {
    let (o, cx) = open("fake-claude.sh", cx);
    let id = o.connect_app("Codex", "work", cx);
    let mut bridge = o.bridge(Some(&id));
    o.approve(&id, cx);
    // Holds the launch's background save after the UI-thread check passed.
    let gate = super::outside_mcp::hold_save_for_test();
    let started = {
        let (runs, data, client, project) =
            (o.runs.clone(), o.data.clone(), id.clone(), o.rig.work_a);
        std::thread::spawn(move || {
            super::outside_harness::Outside::bridge_at(&runs, &data, &client).call(
                "start_thread",
                json!({"project_id": project, "prompt": "held"}),
            )
        })
    };
    gate.wait_until_held(cx);
    o.revoke(&id, cx);
    gate.release();
    cx.run_until_parked();
    let (err, text) = started.join().expect("joined");
    assert!(err, "a held start ran after the revoke: {text}");
    let rows = o
        .rig
        .store
        .lock()
        .expect("lock")
        .list_threads(o.rig.work_a)
        .expect("threads");
    assert!(rows.is_empty(), "a row was made after the revoke");
    let (err, text) = bridge.call("list_projects", json!({}));
    assert!(err && text.contains("revoked"), "{text}");
}
