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
    let (err, text) = bridge.call_in(cx, "list_projects", json!({}));
    assert!(!err, "{text}");

    // A start that reaches the UI thread's queue, then a revoke before the UI thread runs it.
    let ws = o.ws.clone();
    let queued = {
        let (runs, data, client) = (o.runs.clone(), o.data.clone(), id.clone());
        let project = o.rig.work_a;
        std::thread::spawn(move || {
            let mut b = super::outside_harness::Outside::bridge_at(&runs, &data, &client);
            b.call_blocking(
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
    // The live bridge's connection was cut: it answers itself with the closed-connection text.
    let (err, text) = bridge.call_in(cx, "list_projects", json!({}));
    assert!(err && text.contains("SkyeLab closed this connection"), "{text}");
    assert!(!token_file.exists(), "revoke deletes the token file");
    // A new bridge for that client has no token to send.
    let mut again = o.bridge(Some(&id));
    let (err, text) = again.call_in(cx, "list_projects", json!({}));
    assert!(err && text.contains("no token for this app"), "{text}");
}

#[gpui::test]
fn a_start_past_the_ui_check_makes_nothing_once_revoked(cx: &mut TestAppContext) {
    let (o, cx) = open("fake-claude.sh", cx);
    let id = o.connect_app("Codex", "work", cx);
    let mut bridge = o.bridge(Some(&id));
    o.approve(&id, cx);
    // The revoke lands after the UI thread's check passed, right before the launch's save: gpui tests run the
    // save on this thread, so a hook in it revokes rather than a gate that waits.
    let clients = cx.update(|_, cx| cx.global::<super::outside_mcp::OutsideLive>().clients.clone());
    let revoked = id.clone();
    *super::outside_mcp::BEFORE_SAVE.lock().expect("hook") = Some(Box::new(move || {
        super::outside_mcp::lock_clients(&clients).remove(&revoked);
    }));
    let (err, text) = bridge.call_in(
        cx,
        "start_thread",
        json!({"project_id": o.rig.work_a, "prompt": "held"}),
    );
    assert!(err, "a held start ran after the revoke: {text}");
    assert!(text.contains("revoked") || text.contains("no longer allows"), "{text}");
    let rows = o
        .rig
        .store
        .lock()
        .expect("lock")
        .list_threads(o.rig.work_a)
        .expect("threads");
    assert!(rows.is_empty(), "a row was made after the revoke");
    assert!(super::outside_mcp::BEFORE_SAVE.lock().expect("hook").is_none(), "the save never ran its check");
}
