//! Protocol 1.10: a thread's start and follow-ups carry the composer's model, effort, mode and attachments, and a
//! project names its folder's provider on the serving machine.

use serde_json::json;
use skyelab_protocol::{
    Call, MAX_WIRE_ATTACHMENT_BYTES, MAX_WIRE_ATTACHMENTS, Project, Request,
    TURN_OPTIONS_SINCE_MINOR, TurnOptions, VERSION, WireAttachment,
};

#[test]
fn version_is_1_10_or_newer() {
    const { assert!(VERSION.minor >= 10) };
    assert_eq!(TURN_OPTIONS_SINCE_MINOR, 10);
}

#[test]
fn start_thread_carries_options() {
    let call = Call::StartThread {
        project_id: 4,
        prompt: "fix it".into(),
        options: Some(TurnOptions {
            worktree_base: None,
            model: Some("opus".into()),
            effort: Some("high".into()),
            mode: Some("plan".into()),
            attachments: vec![WireAttachment::new("a.png", b"\x89PNG")],
            worktree: false,
        }),
    };
    let text = serde_json::to_string(&Request {
        id: 1,
        call: call.clone(),
    })
    .expect("serializes");
    let value: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(value["params"]["options"]["model"], json!("opus"));
    assert_eq!(
        value["params"]["options"]["attachments"][0]["data"],
        json!("iVBORw==")
    );
    let back = Request::parse(&text).expect("parses");
    assert_eq!(back.call, call);
}

#[test]
fn calls_without_options_keep_the_1_9_shape() {
    let req = Request::parse(
        &json!({"id": 1, "method": "send_message", "params": {"thread_id": 3, "text": "more"}})
            .to_string(),
    )
    .expect("parses");
    assert_eq!(
        req.call,
        Call::SendMessage {
            thread_id: 3,
            text: "more".into(),
            options: None
        }
    );
    let out = serde_json::to_value(&req).expect("serializes");
    assert!(out["params"].get("options").is_none());
}

#[test]
fn project_names_its_provider() {
    let p: Project = serde_json::from_value(
        json!({"id": 1, "name": "demo", "path": "/w/demo", "provider": "codex"}),
    )
    .expect("parses");
    assert_eq!(p.provider.as_deref(), Some("codex"));
    let old: Project = serde_json::from_value(json!({"id": 1, "name": "demo", "path": "/w/demo"}))
        .expect("parses");
    assert_eq!(old.provider, None);
    assert!(
        serde_json::to_value(&old)
            .expect("json")
            .get("provider")
            .is_none()
    );
}

#[test]
fn decoded_refuses_too_many_or_too_large_or_bad_base64() {
    let ok = TurnOptions {
        attachments: vec![WireAttachment::new("dir/../a.txt", b"hello")],
        ..Default::default()
    };
    let files = ok.decoded().expect("fits");
    // Only a file name crosses: no folder from the sending machine.
    assert_eq!(files, vec![("a.txt".to_owned(), b"hello".to_vec())]);

    let many = TurnOptions {
        attachments: (0..=MAX_WIRE_ATTACHMENTS)
            .map(|i| WireAttachment::new(format!("{i}.txt"), b"x"))
            .collect(),
        ..Default::default()
    };
    assert!(many.decoded().is_err());

    let big = vec![b'a'; MAX_WIRE_ATTACHMENT_BYTES / 2 + 1];
    let large = TurnOptions {
        attachments: vec![
            WireAttachment::new("a.txt", &big),
            WireAttachment::new("b.txt", &big),
        ],
        ..Default::default()
    };
    assert!(large.decoded().is_err());

    let bad = TurnOptions {
        attachments: vec![WireAttachment {
            name: "a.txt".into(),
            data: "!!!".into(),
        }],
        ..Default::default()
    };
    assert!(bad.decoded().is_err());

    let spoof = TurnOptions {
        attachments: vec![WireAttachment::new("report\u{202E}gnp.exe", b"x")],
        ..Default::default()
    };
    // A bidi override can't make a name look like it ends in another extension.
    assert_eq!(spoof.decoded().expect("fits")[0].0, "reportgnp.exe");

    let nameless = TurnOptions {
        attachments: vec![WireAttachment::new("../", b"x")],
        ..Default::default()
    };
    assert!(nameless.decoded().is_err());
}

#[test]
fn empty_options_say_so() {
    assert!(TurnOptions::default().is_empty());
    assert!(
        !TurnOptions {
            mode: Some("plan".into()),
            ..Default::default()
        }
        .is_empty()
    );
}
