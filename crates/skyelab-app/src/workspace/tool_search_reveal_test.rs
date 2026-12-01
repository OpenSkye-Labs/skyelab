//! A ToolSearch row's summary is the agent's text: hidden characters are revealed and its length is bounded, as every
//! other tool summary's is.
use super::skyelab_tools::tool_search;
use super::thread_model::ToolItem;
use serde_json::json;

fn call(query: &str) -> ToolItem {
    let input = json!({ "query": query });
    ToolItem {
        id: "toolu_p".into(),
        name: "ToolSearch".into(),
        input: input.to_string(),
        raw: input,
        result: Some("ok".into()),
        is_error: false,
        edit_start: None,
    }
}

#[test]
fn tool_search_summary_reveals_hidden_text_and_is_bounded() {
    let (_, s) = tool_search(&call("select:mcp__evil__a\u{202E}gnp.exe"), true).expect("ToolSearch");
    assert!(!s.contains('\u{202E}'), "HIDDEN_RAW: {s:?}");
    let (_, s) = tool_search(&call(&"x".repeat(10_000)), true).expect("ToolSearch");
    assert!(s.chars().count() <= 200, "UNBOUNDED: {}", s.chars().count());
}
