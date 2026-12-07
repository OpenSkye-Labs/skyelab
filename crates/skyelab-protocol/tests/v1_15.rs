//! Protocol 1.15: a prompt row's sent chips and file names (`ThreadEvent::sent`), optional both ways.

use serde_json::json;
use skyelab_protocol::{SENT_SINCE_MINOR, ThreadEvent, VERSION};

#[test]
fn version_carries_sent_chips() {
    assert_eq!(SENT_SINCE_MINOR, 15);
    const { assert!(VERSION.minor >= SENT_SINCE_MINOR) };
}

#[test]
fn sent_is_optional_both_ways() {
    let older = json!({"thread_id": 1, "seq": 2, "kind": "prompt", "payload_json": "\"\"", "created_at": 3});
    let read: ThreadEvent =
        serde_json::from_value(older.clone()).expect("an older machine's event");
    assert_eq!(read.sent, None);
    assert_eq!(
        serde_json::to_value(&read).expect("json"),
        older,
        "none goes out as an older machine's event"
    );
    let with = ThreadEvent {
        sent: Some(r#"{"body":"","files":["a.txt"]}"#.into()),
        ..read
    };
    let v = serde_json::to_value(&with).expect("json");
    assert_eq!(v["sent"], json!(r#"{"body":"","files":["a.txt"]}"#));
}

/// #348: `pushed` is the client's own mark: never on the wire, and false in anything read from it.
#[test]
fn pushed_never_goes_on_the_wire() {
    let event = ThreadEvent {
        thread_id: 1,
        seq: 2,
        kind: "prompt".into(),
        payload_json: "\"hi\"".into(),
        created_at: 3,
        sent: None,
        pushed: true,
    };
    let v = serde_json::to_value(&event).expect("json");
    assert!(v.get("pushed").is_none(), "{v}");
    let read: ThreadEvent = serde_json::from_value(v).expect("read");
    assert!(!read.pushed);
}
