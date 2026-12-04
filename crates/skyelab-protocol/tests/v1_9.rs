//! Protocol 1.9: a machine's resources (providers, models, accounts, usage limits), answered to `subscribe_resources`
//! and pushed whole after each change.

use serde_json::json;
use skyelab_protocol::{
    AccountInfo, Call, MachineResources, ModelOption, ProviderInfo, RESOURCES_SINCE_MINOR, Reply,
    Request, ServerMessage, UsageLimit, VERSION,
};

fn sample() -> MachineResources {
    MachineResources {
        providers: vec![ProviderInfo {
            kind: "claude".into(),
            label: "Claude Code".into(),
            version: Some("2.1.0 (Claude Code)".into()),
            models: vec![ModelOption {
                id: "opus".into(),
                label: "Opus".into(),
                efforts: vec!["low".into(), "high".into()],
                default_effort: None,
                is_default: false,
            }],
            permission_modes: vec!["default".into(), "plan".into()],
        }],
        accounts: vec![AccountInfo {
            id: "work".into(),
            label: "Work".into(),
            provider: "claude".into(),
            signed_in: Some(true),
            usage: vec![UsageLimit {
                label: "5h".into(),
                used_percent: 42,
                resets_at: Some(1_800_000_000),
                at_ms: 5,
            }],
            limited: false,
            limited_until: None,
            spend: Vec::new(),
            models: Vec::new(),
        }],
    }
}

#[test]
fn the_call_reply_and_push_round_trip() {
    const { assert!(VERSION.minor >= RESOURCES_SINCE_MINOR) };
    let req = Request {
        id: 7,
        call: Call::SubscribeResources,
    };
    let wire = serde_json::to_value(&req).expect("serializes");
    assert_eq!(wire, json!({"id": 7, "method": "subscribe_resources"}));
    assert_eq!(
        serde_json::from_value::<Request>(wire).expect("parses"),
        req
    );
    for msg in [
        ServerMessage::Response {
            id: 7,
            result: Reply::Resources(sample()),
        },
        ServerMessage::Resources(sample()),
    ] {
        let text = msg.to_json();
        assert_eq!(
            serde_json::from_str::<ServerMessage>(&text).expect("parses"),
            msg
        );
    }
}

#[test]
fn optional_fields_may_be_missing() {
    let lean: MachineResources = serde_json::from_value(json!({
        "providers": [{"kind": "codex", "label": "Codex"}],
        "accounts": [{"id": "a", "label": "A", "provider": "codex"}]
    }))
    .expect("parses");
    assert_eq!(lean.providers[0].version, None);
    assert!(lean.providers[0].models.is_empty());
    assert_eq!(lean.accounts[0].signed_in, None);
    assert!(lean.accounts[0].usage.is_empty());
    let empty: MachineResources = serde_json::from_value(json!({})).expect("empty parses");
    assert_eq!(empty, MachineResources::default());
}

#[test]
fn bounded_cuts_lists_and_cleans_text_from_another_machine() {
    let mut r = sample();
    r.accounts[0].label = format!("W\u{2060}o\u{202E}r\u{FE0F}k\u{E0041}\n{}", "x".repeat(500));
    r.accounts[0].usage[0].used_percent = 5000;
    r.accounts = std::iter::repeat_n(r.accounts[0].clone(), 1000).collect();
    r.providers[0].models = std::iter::repeat_n(r.providers[0].models[0].clone(), 5000).collect();
    let b = r.bounded();
    assert_eq!(b.accounts.len(), skyelab_protocol::MAX_RESOURCE_ITEMS);
    assert_eq!(
        b.providers[0].models.len(),
        skyelab_protocol::MAX_RESOURCE_ITEMS
    );
    let label = &b.accounts[0].label;
    assert!(label.starts_with("Work"), "{label:?}");
    assert!(!label.contains(['\u{202E}', '\n']), "{label:?}");
    assert!(label.chars().count() <= skyelab_protocol::MAX_RESOURCE_TEXT);
    assert_eq!(b.accounts[0].usage[0].used_percent, 1000);
}
