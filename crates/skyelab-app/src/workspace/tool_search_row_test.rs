//! #145: Claude's ToolSearch calls (loading deferred tool schemas) read as "Loaded tools" with each tool's friendly
//! name, never the raw `mcp__skyelab__…` names #50 took out of the delegation rows.

use super::skyelab_tools::{friendly_name, tool_search};
use super::thread_model::ToolItem;
use serde_json::{Value, json};

fn call(input: Value, result: Option<&str>, is_error: bool) -> ToolItem {
    ToolItem {
        id: "toolu_1".into(),
        name: "ToolSearch".into(),
        input: serde_json::to_string_pretty(&input).expect("json"),
        raw: input,
        result: result.map(str::to_owned),
        is_error,
        edit_start: None,
    }
}

#[test]
fn a_select_reads_as_loaded_tools_by_friendly_name() {
    let input = json!({"query": "select:mcp__skyelab__start_thread,mcp__skyelab__wait_thread,ExitPlanMode"});
    let (label, summary) = tool_search(&call(input.clone(), Some("ok"), false), true).expect("a ToolSearch");
    assert_eq!(label, "Loaded tools");
    assert_eq!(summary, "Start a thread, Wait for a thread, ExitPlanMode");
    assert!(!format!("{label}{summary}").contains("mcp__"));
    let (running, _) = tool_search(&call(input.clone(), None, false), true).expect("a ToolSearch");
    assert_eq!(running, "Loading tools");
    let (failed, _) = tool_search(&call(input, Some("no"), true), true).expect("a ToolSearch");
    assert_eq!(failed, "Failed to load tools");
}

#[test]
fn other_mcp_tools_name_their_server() {
    assert_eq!(friendly_name("mcp__github__create_issue"), "create_issue (github)");
    assert_eq!(friendly_name("mcp__skyelab__list_projects"), "List projects");
    assert_eq!(friendly_name("Read"), "Read");
    let input = json!({"query": "select:mcp__t3-code__device_open"});
    let (_, summary) = tool_search(&call(input, Some("ok"), false), true).expect("a ToolSearch");
    assert_eq!(summary, "device_open (t3-code)");
}

#[test]
fn a_keyword_search_shows_its_words_and_other_tools_are_not_ours() {
    let input = json!({"query": "+slack send", "max_results": 5});
    let (_, summary) = tool_search(&call(input, Some("ok"), false), true).expect("a ToolSearch");
    assert_eq!(summary, "+slack send");
    let mut bash = call(json!({"command": "ls"}), None, false);
    bash.name = "Bash".into();
    assert_eq!(tool_search(&bash, true), None);
}
