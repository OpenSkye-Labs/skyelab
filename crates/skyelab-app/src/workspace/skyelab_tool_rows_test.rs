//! Acceptance (#50): SkyeLab's own delegation tools read as actions (T3's "Started a T3 thread"), name the child they
//! acted on as a link when it is one of this thread's children, and show a prompt as text, not escaped JSON.

use super::skyelab_tools::row;
use super::thread_model::ToolItem;
use gpui::SharedString;
use serde_json::{Value, json};

fn call(name: &str, input: Value, result: Option<&str>, is_error: bool) -> ToolItem {
    ToolItem {
        id: "toolu_1".into(),
        name: name.into(),
        input: serde_json::to_string_pretty(&input).expect("json"),
        raw: input,
        result: result.map(str::to_owned),
        is_error,
        edit_start: None,
    }
}

/// Thread 7 is this thread's child; any other id isn't.
fn titles(id: i64) -> Option<SharedString> {
    (id == 7).then(|| "Test plan for the parser".into())
}

#[test]
fn each_delegation_tool_reads_as_an_action_by_state() {
    let start = json!({"project_id": 2, "prompt": "Read-only task.\nList the tests."});
    let name = "mcp__skyelab__start_thread";
    let running = row(&call(name, start.clone(), None, false), true, titles).expect("ours");
    assert_eq!(running.label, "Starting a thread");
    let done = row(
        &call(name, start.clone(), Some(r#"{"thread_id":7}"#), false),
        true,
        titles,
    )
    .expect("ours");
    assert_eq!(done.label, "Started a thread");
    let failed = row(&call(name, start.clone(), Some("no such project"), true), true, titles).expect("ours");
    assert_eq!(failed.label, "Failed to start a thread");
    let stopped = row(&call(name, start, None, false), false, titles).expect("ours");
    assert_eq!(stopped.label, "Stopped starting a thread");

    let done = |tool: &str, input: Value| {
        row(&call(&format!("mcp__skyelab__{tool}"), input, Some("{}"), false), true, titles)
            .expect("ours")
            .label
    };
    let on = json!({"thread_id": 7});
    assert_eq!(done("list_projects", json!({})), "Listed projects");
    assert_eq!(done("list_machines", json!({})), "Listed machines");
    assert_eq!(done("thread_status", on.clone()), "Checked a thread");
    assert_eq!(done("read_thread", on.clone()), "Read a thread");
    assert_eq!(done("send_message", json!({"thread_id": 7, "text": "go on"})), "Sent to a thread");
    assert_eq!(done("wait_thread", json!({"thread_id": 7, "timeout_s": 30})), "Waited for a thread");
    let waiting = row(
        &call("mcp__skyelab__wait_thread", json!({"thread_id": 7, "timeout_s": 30}), None, false),
        true,
        titles,
    )
    .expect("ours");
    assert_eq!(waiting.label, "Waiting for a thread");
}

#[test]
fn only_skyelabs_own_tools_get_phrases() {
    let input = json!({"thread_id": 7});
    for name in [
        "Bash",
        "start_thread",
        "mcp__other__start_thread",
        "mcp__skyelab__browser_open",
        "mcp__skyelab__html_render",
    ] {
        assert!(row(&call(name, input.clone(), None, false), true, titles).is_none(), "{name}");
    }
}

#[test]
fn the_row_links_the_child_it_acted_on() {
    let start = json!({"project_id": 2, "prompt": "x"});
    let started = |result: &str| {
        row(&call("mcp__skyelab__start_thread", start.clone(), Some(result), false), true, titles)
            .expect("ours")
            .child
    };
    assert_eq!(started(r#"{"thread_id":7}"#), Some((7, "Test plan for the parser".into())));
    assert_eq!(started(r#"{"thread_id":8}"#), None, "not this thread's child: no link");
    assert_eq!(started("not json"), None);
    let wait = |input: Value| {
        row(&call("mcp__skyelab__wait_thread", input, None, false), true, titles)
            .expect("ours")
            .child
    };
    assert_eq!(wait(json!({"thread_id": 7, "timeout_s": 5})), Some((7, "Test plan for the parser".into())));
    // Another machine's ids are that machine's: thread 7 there is not our child 7.
    let remote = json!({"thread_id": 7, "timeout_s": 5, "machine": "mini.tail1.ts.net"});
    assert_eq!(wait(remote), None);
    let remote_start = json!({"project_id": 2, "prompt": "x", "machine": "mini.tail1.ts.net"});
    let r = row(
        &call("mcp__skyelab__start_thread", remote_start, Some(r#"{"thread_id":7}"#), false),
        true,
        titles,
    )
    .expect("ours");
    assert_eq!(r.child, None);
}

#[test]
fn a_prompt_shows_as_text() {
    let start = json!({"project_id": 2, "prompt": "Read-only task.\nList the tests."});
    let r = row(&call("mcp__skyelab__start_thread", start, None, false), true, titles).expect("ours");
    assert_eq!(r.input.as_deref(), Some("Read-only task.\nList the tests."));
    let send = json!({"thread_id": 7, "text": "Now the\nfixtures."});
    let r = row(&call("mcp__skyelab__send_message", send, None, false), true, titles).expect("ours");
    assert_eq!(r.input.as_deref(), Some("Now the\nfixtures."));
    let wait = json!({"thread_id": 7, "timeout_s": 5});
    let r = row(&call("mcp__skyelab__wait_thread", wait, None, false), true, titles).expect("ours");
    assert_eq!(r.input, None, "no prompt: the JSON input stays");
}
