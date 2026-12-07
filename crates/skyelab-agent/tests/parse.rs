use serde_json::json;
use skyelab_agent::{Block, Event};

#[test]
fn parses_fixture() {
    let text = include_str!("fixtures/session.jsonl");
    let events: Vec<Event> = text.lines().map(Event::parse).collect();
    assert_eq!(
        events[0],
        Event::Init {
            session_id: "sess-1".into(),
            model: "claude-opus-5-5".into()
        }
    );
    assert_eq!(
        events[1],
        Event::Assistant {
            content: vec![
                Block::Thinking {
                    thinking: "hm".into()
                },
                Block::Text {
                    text: "Listing files.".into()
                },
                Block::ToolUse {
                    id: "toolu_1".into(),
                    name: "Bash".into(),
                    input: json!({"command": "ls"})
                },
            ]
        }
    );
    assert_eq!(
        events[2],
        Event::User {
            content: vec![Block::ToolResult {
                tool_use_id: "toolu_1".into(),
                content: json!("a.txt\nb.txt"),
                is_error: false,
                edit_start: None,
            }]
        }
    );
    assert!(matches!(&events[3], Event::Unknown(v) if v["type"] == "rate_limit_event"));
    assert_eq!(events[4], Event::Unknown(json!("not json at all")));
    assert_eq!(
        events[5],
        Event::Result {
            is_error: false,
            duration_ms: 1234,
            total_cost_usd: 0.0123,
            result: Some("Done.".into()),
            prompts: 1,
            usage: None,
            turn_cost_usd: None,
        }
    );
}

#[test]
fn events_round_trip_through_json() {
    let line = r#"{"type":"assistant","message":{"content":[{"type":"thinking","thinking":"x"},{"type":"text","text":"hi"},{"type":"tool_use","id":"t","name":"Bash","input":{"command":"ls"}}]}}"#;
    for event in [
        skyelab_agent::Event::parse(line),
        skyelab_agent::Event::parse("not json"),
        skyelab_agent::Event::parse(
            r#"{"type":"result","is_error":true,"duration_ms":1,"result":null}"#,
        ),
    ] {
        let json = serde_json::to_string(&event).expect("serialize");
        assert_eq!(
            serde_json::from_str::<skyelab_agent::Event>(&json).expect("parse"),
            event
        );
    }
}

/// Rows stored before `prompts` existed (and remote clients built before it) still load: they answered one prompt.
#[test]
fn a_stored_result_without_prompts_answered_one() {
    let old: Event = serde_json::from_str(
        r#"{"Result":{"is_error":false,"duration_ms":5,"total_cost_usd":0.0,"result":"All done"}}"#,
    )
    .expect("an old row parses");
    assert!(matches!(old, Event::Result { prompts: 1, .. }), "{old:?}");
}

#[test]
fn rate_limit_events_name_their_window() {
    let line = |t: &str, u: &str| {
        Event::parse(&format!(
            r#"{{"type":"rate_limit_event","rate_limit_info":{{"status":"allowed","rateLimitType":"{t}"{u}}}}}"#
        ))
    };
    assert_eq!(
        line("seven_day", r#","utilization":0.62"#).rate_limit(),
        Some(("Weekly", 0.62))
    );
    assert_eq!(
        line("five_hour", r#","utilization":1.5"#).rate_limit(),
        Some(("5h", 1.0))
    );
    // Most events carry only a status; an unknown window is not guessed at.
    assert_eq!(line("seven_day", "").rate_limit(), None);
    assert_eq!(line("overage", r#","utilization":0.1"#).rate_limit(), None);
    assert_eq!(Event::parse(r#"{"type":"result"}"#).rate_limit(), None);
}

/// A failed result's text: an aborted turn (the user's interrupt) reads `interrupted`, like Codex's; otherwise
/// Claude's `errors` stand in for a missing `result`, without its internal diagnostics.
#[test]
fn failed_results_carry_their_reason() {
    let text = |v: serde_json::Value| match Event::parse(&v.to_string()) {
        Event::Result { result, .. } => result,
        other => panic!("a result: {other:?}"),
    };
    let base = json!({"type":"result","subtype":"error_during_execution","is_error":true,"duration_ms":1,
        "errors":["[ede_diagnostic] stop_reason=null","Error: Request was aborted."]});
    let mut aborted = base.clone();
    aborted["terminal_reason"] = json!("aborted_streaming");
    assert_eq!(text(aborted).as_deref(), Some("interrupted"));
    let mut key = base.clone();
    key["errors"] = json!(["[ede_diagnostic] x", "Invalid API key · Please run /login"]);
    assert_eq!(
        text(key).as_deref(),
        Some("Invalid API key · Please run /login")
    );
    let mut said = base;
    said["result"] = json!("API Error: 500");
    assert_eq!(text(said).as_deref(), Some("API Error: 500"), "result wins");
    let ok = json!({"type":"result","subtype":"success","is_error":false,"duration_ms":1,"result":"done",
        "terminal_reason":"aborted_streaming"});
    assert_eq!(
        text(ok).as_deref(),
        Some("done"),
        "a success keeps its text"
    );
}

/// #329: Claude's `prompt_suggestion` line is a suggestion; a blank one is none.
#[test]
fn prompt_suggestions_parse_and_blank_ones_drop() {
    let line =
        json!({"type":"prompt_suggestion","suggestion":"  run the tests  ","session_id":"s"});
    assert_eq!(
        Event::parse(&line.to_string()),
        Event::Suggestion {
            text: "run the tests".into()
        }
    );
    let blank = json!({"type":"prompt_suggestion","suggestion":"  "});
    assert!(!matches!(
        Event::parse(&blank.to_string()),
        Event::Suggestion { .. }
    ));
}
