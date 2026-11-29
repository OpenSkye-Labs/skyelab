//! Criteria 5–6: a client reaches only the threads it started; wait, interrupt, stop, and the Full-access refusal.
#![cfg(unix)]

use super::outside_harness::{open, started, wait_until};
use gpui::TestAppContext;
use serde_json::{Value, json};

#[gpui::test]
fn a_client_reaches_only_its_own_threads(cx: &mut TestAppContext) {
    let (o, cx) = open("fake-claude-delegate.sh", cx);
    let (mine, theirs) = (
        o.connect_app("Claude Code", "work", cx),
        o.connect_app("Codex", "work", cx),
    );
    let (mut a, mut b) = (o.bridge(Some(&mine)), o.bridge(Some(&theirs)));
    o.approve(&mine, cx);
    o.approve(&theirs, cx);
    let (_, text) = a.call_in(cx, "start_thread",
        json!({"project_id": o.rig.work_a, "prompt": "mine"}),
    );
    let my_thread = started(&text);
    let (_, text) = b.call_in(cx, "start_thread",
        json!({"project_id": o.rig.work_b, "prompt": "theirs"}),
    );
    let their_thread = started(&text);
    // The user's own thread in a work project.
    let work_a = std::fs::canonicalize(o.rig._home.path())
        .expect("home")
        .join("work-a");
    let user_thread = o
        .rig
        .store
        .lock()
        .expect("lock")
        .create_thread(&skyelab_store::NewThread {
            project_id: o.rig.work_a,
            title: "my own",
            cwd: &work_a,
            account_id: "work",
            status: "idle",
        })
        .expect("thread")
        .id;

    let (err, text) = a.call_in(cx, "list_threads", json!({}));
    assert!(!err, "{text}");
    let ids: Vec<i64> = serde_json::from_str::<Value>(&text).expect("json")["threads"]
        .as_array()
        .expect("threads")
        .iter()
        .filter_map(|t| t["thread_id"].as_i64())
        .collect();
    assert_eq!(ids, vec![my_thread], "{text}");

    for other in [their_thread, user_thread] {
        for (tool, args) in [
            ("thread_status", json!({"thread_id": other})),
            ("read_thread", json!({"thread_id": other})),
            ("send_message", json!({"thread_id": other, "text": "hi"})),
            ("wait_thread", json!({"thread_id": other, "timeout_s": 1})),
            ("interrupt_thread", json!({"thread_id": other})),
            ("stop_thread", json!({"thread_id": other})),
        ] {
            let (err, text) = a.call_in(cx, tool, args);
            assert!(
                err && text.contains(&format!("no thread {other} you started")),
                "{tool}: {text}"
            );
        }
    }
}

#[gpui::test]
fn wait_interrupt_stop_and_full_access(cx: &mut TestAppContext) {
    let (o, cx) = open("fake-claude.sh", cx);
    let id = o.connect_app("Claude Code", "work", cx);
    let mut a = o.bridge(Some(&id));
    o.approve(&id, cx);

    // A finished turn: wait says done, with the turn's result.
    let (_, text) = a.call_in(cx, "start_thread",
        json!({"project_id": o.rig.work_a, "prompt": "quick"}),
    );
    let quick = started(&text);
    let (err, text) = a.call_in(cx, "wait_thread", json!({"thread_id": quick, "timeout_s": 45}));
    assert!(!err, "{text}");
    let v: Value = serde_json::from_str(&text).expect("json");
    assert_eq!(v["done"], json!(true), "{text}");
    assert!(v.get("turn").is_some(), "{text}");
    let (err, text) = a.call_in(cx, "wait_thread", json!({"thread_id": quick, "timeout_s": 46}));
    assert!(err && text.contains("45"), "{text}");

    // A turn that never ends: interrupt ends it.
    let (_, text) = a.call_in(cx, "start_thread",
        json!({"project_id": o.rig.work_a, "prompt": "hang"}),
    );
    let held = started(&text);
    let store = o.rig.store.clone();
    // The fake has read the prompt and is holding its turn (it echoes each stdin line). Not the store's "running":
    // the fake's canned opening turn can end before it reads the prompt, so that status may come and go first.
    wait_until(cx, "the agent holds the hang turn", |_| {
        store
            .lock()
            .expect("lock")
            .events_since(held, 0)
            .expect("events")
            .iter()
            .any(|e| e.payload_json.contains(r#""content":"hang""#) && e.payload_json.contains("Unknown"))
    });
    let (err, text) = a.call_in(cx, "interrupt_thread", json!({"thread_id": held}));
    assert!(!err, "{text}");
    // The interrupt reached the agent and ended its turn the way Claude Code ends an aborted one.
    wait_until(cx, "the aborted turn's result", |_| {
        store
            .lock()
            .expect("lock")
            .events_since(held, 0)
            .expect("events")
            .iter()
            .skip_while(|e| !e.payload_json.contains(r#""subtype":"interrupt""#))
            .any(|e| e.payload_json.contains(r#""result":"interrupted""#))
    });

    // Any mode looser than Ask or Plan takes the thread over: outside sends are refused.
    for (mode, label) in [
        (skyelab_agent::Mode::AcceptEdits, "Accept edits"),
        (skyelab_agent::Mode::Bypass, "Full access"),
    ] {
        o.ws.update(cx, |ws, cx| ws.set_thread_mode_for_test(held, mode, cx));
        let (err, text) =
            a.call_in(cx, "send_message", json!({"thread_id": held, "text": "go on"}));
        assert!(err && text.contains(&format!("switched to {label}")), "{text}");
    }

    // Stop ends the agent.
    let (err, text) = a.call_in(cx, "stop_thread", json!({"thread_id": held}));
    assert!(!err, "{text}");
    wait_until(cx, "stopped", |_| {
        store
            .lock()
            .expect("lock")
            .thread(held)
            .expect("read")
            .is_some_and(|t| !skyelab_core::delegation::is_live(&t.status))
    });
}
