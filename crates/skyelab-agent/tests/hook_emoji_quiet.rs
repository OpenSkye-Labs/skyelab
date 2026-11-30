//! Emoji (variation selectors, joiners) and Persian joiners are ordinary text: the hook keeps quiet for them.

#[test]
fn an_emoji_with_a_variation_selector_or_joiner_gets_no_ask() {
    for content in [
        "\u{26A0}\u{FE0F} Note",
        "dev \u{1F469}\u{200D}\u{1F4BB}",
        "\u{0645}\u{06CC}\u{200C}\u{062E}\u{0648}\u{0627}\u{0647}\u{0645}",
    ] {
        let input = serde_json::json!({
            "hook_event_name": "PreToolUse", "permission_mode": "acceptEdits", "tool_name": "Write",
            "tool_input": {"file_path": "/w/README.md", "content": content}
        })
        .to_string();
        assert_eq!(
            skyelab_agent::pre_tool_hook::answer(input.as_bytes()),
            None,
            "EMOJI_ASKS: {content:?}"
        );
    }
}
