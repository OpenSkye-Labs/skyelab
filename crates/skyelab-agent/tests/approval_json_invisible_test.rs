//! The approval card's JSON shows invisible characters (bidi, zero-width, tags) as escapes, never raw.

use serde_json::json;
use skyelab_agent::Event;
use skyelab_agent::timeline::{Item, Items, Record, apply};

#[test]
fn approval_json_shows_invisible_characters_escaped() {
    let mut items = Items::default();
    let input = json!({"command": "echo ok\u{202E}fr- mr\u{E0041}", "extra": 1});
    apply(
        &mut items,
        &Record::Agent(Event::Permission {
            id: "p".into(),
            tool: "Bash".into(),
            input: input.clone(),
        }),
    );
    let Some(Item::Approval(a)) = items.last() else {
        panic!("no approval item")
    };
    let raw: Vec<char> = a
        .input
        .chars()
        .filter(|c| matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'))
        .collect();
    assert!(raw.is_empty(), "RAW_INVISIBLE_IN_APPROVAL_JSON: {raw:?}");
    let back: serde_json::Value = serde_json::from_str(&a.input).expect("still valid JSON");
    assert_eq!(
        back, input,
        "the escapes read back as the characters the agent sent"
    );
}
