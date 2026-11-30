//! An incomplete hook event (no `tool_input`) is unreadable: the hook asks.

#[test]
fn an_event_without_tool_input_asks() {
    let reply = skyelab_agent::pre_tool_hook::answer(b"{}");
    assert!(
        reply.is_some_and(|r| r.contains("\"ask\"")),
        "EMPTY_EVENT_NO_ASK"
    );
}
