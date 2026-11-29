//! Criterion 14: a thread an outside client started, and a local child that thread starts, get no browser, device,
//! html or machine tools, before and after a resume.
#![cfg(unix)]

use super::delegation_test::{tool_result, wait_result};
use super::outside_harness::{open, started, wait_until};
use gpui::TestAppContext;
use serde_json::json;

#[gpui::test]
fn outside_rooted_threads_get_only_local_delegation_tools(cx: &mut TestAppContext) {
    let (o, cx) = open("fake-claude-delegate.sh", cx);
    let id = o.connect_app("Claude Code", "work", cx);
    let mut bridge = o.bridge(Some(&id));
    o.approve(&id, cx);
    let store = o.rig.store.clone();

    // The outside thread starts a local child of its own.
    let (err, text) = bridge.call_in(cx, "start_thread",
        json!({"project_id": o.rig.work_a, "prompt": format!("delegate {}", o.rig.work_b)}),
    );
    assert!(!err, "{text}");
    let outside_thread = started(&text);
    let (err, text) = wait_result(cx, &store, outside_thread, 0);
    assert!(!err, "the outside thread's local delegation: {text}");
    let child = store
        .lock()
        .expect("lock")
        .child_threads(outside_thread)
        .expect("children")[0]
        .id;

    for thread in [outside_thread, child] {
        let first = tool_count(&store, thread);
        for (k, call) in [
            r#"mcp:browser_open:{"url":"https://example.com"}"#.to_owned(),
            r#"mcp:device_list:{}"#.to_owned(),
            r#"mcp:html_render:{"html":"<p>x</p>","title":"x"}"#.to_owned(),
            format!(
                r#"mcp:start_thread:{{"project_id":{},"prompt":"x","machine":"desk.example.ts.net"}}"#,
                o.rig.work_b
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let (err, text) = drive_call(&o, &mut bridge, thread, outside_thread, &call, cx);
            assert!(!err, "thread {thread}: sending {call} failed: {text}");
            let (err, text) = wait_result(cx, &store, thread, first + k);
            assert!(
                err && text.contains("not available"),
                "thread {thread}: {call}: {text}"
            );
        }
    }

    // After a stop and a resume, the outside thread is still limited.
    let (err, text) = bridge.call_in(cx, "stop_thread", json!({"thread_id": outside_thread}));
    assert!(!err, "{text}");
    wait_until(cx, "stopped", |_| {
        store
            .lock()
            .expect("lock")
            .thread(outside_thread)
            .expect("read")
            .is_some_and(|t| !skyelab_core::delegation::is_live(&t.status))
    });
    // A prompt to the stopped thread resumes it, as the user's would.
    let n = tool_count(&store, outside_thread);
    super::delegation_test::send(
        &o.ws
            .read_with(cx, |ws, cx| ws.open_view(outside_thread, cx))
            .expect("tab"),
        r#"mcp:browser_open:{"url":"https://example.com"}"#,
        cx,
    );
    wait_until(cx, "resumed", |_| {
        store
            .lock()
            .expect("lock")
            .thread(outside_thread)
            .expect("read")
            .is_some_and(|t| skyelab_core::delegation::is_live(&t.status))
    });
    let (err, text) = wait_result(cx, &store, outside_thread, n);
    assert!(
        err && text.contains("not available"),
        "after resume: {text}"
    );
}

/// How many MCP tool results `thread` has stored so far.
fn tool_count(store: &super::SharedStore, thread: i64) -> usize {
    (0..)
        .take_while(|n| tool_result(store, thread, *n).is_some())
        .count()
}

/// Has `thread`'s own agent make `call`: the outside thread through the client's `send_message` (returns that
/// send's outcome), its child from its tab (always `(false, "")`: a tab send has no answer of its own).
fn drive_call(
    o: &super::outside_harness::Outside,
    bridge: &mut super::outside_harness::Bridge,
    thread: i64,
    outside_thread: i64,
    call: &str,
    cx: &mut gpui::VisualTestContext,
) -> (bool, String) {
    if thread == outside_thread {
        let (err, text) = bridge.call_in(cx, "wait_thread", json!({"thread_id": thread, "timeout_s": 30}));
        assert!(!err, "{text}");
        return bridge.call_in(cx, "send_message", json!({"thread_id": thread, "text": call}));
    }
    let view =
        o.ws.read_with(cx, |ws, cx| ws.open_view(thread, cx))
            .expect("child tab");
    super::delegation_test::send(&view, call, cx);
    (false, String::new())
}
