//! Protocol 1.13: a terminal on another machine (open, write, resize, close, and its pushed output).

use serde_json::json;
use skyelab_protocol::{
    Call, MAX_TERMINAL_INPUT, Project, Request, ScriptRef, ServerMessage, TERMINALS_SINCE_MINOR,
    TerminalEvent, VERSION, terminal_input,
};

#[test]
fn version_carries_the_terminal_calls() {
    assert_eq!(TERMINALS_SINCE_MINOR, 13);
    const { assert!(VERSION.minor >= TERMINALS_SINCE_MINOR) };
}

#[test]
fn terminal_calls_round_trip() {
    let open: Request =
        serde_json::from_value(json!({"id": 1, "method": "terminal_open", "params": {
        "terminal_id": 7, "project_id": 3, "cols": 80, "rows": 24}}))
        .unwrap();
    assert_eq!(
        open.call,
        Call::TerminalOpen {
            terminal_id: 7,
            project_id: 3,
            thread_id: None,
            script_id: None,
            cols: 80,
            rows: 24,
        }
    );
    for call in [
        Call::TerminalWrite {
            terminal_id: 7,
            data: "aGk=".into(),
        },
        Call::TerminalResize {
            terminal_id: 7,
            cols: 100,
            rows: 30,
        },
        Call::TerminalClose { terminal_id: 7 },
    ] {
        let back: Call = serde_json::from_str(&serde_json::to_string(&call).unwrap()).unwrap();
        assert_eq!(back, call);
    }
}

#[test]
fn output_and_exit_are_pushed_as_terminal_messages() {
    let out = ServerMessage::Terminal(TerminalEvent::output(7, b"\x1b[1mhi\xff"));
    let back: ServerMessage = serde_json::from_str(&out.to_json()).unwrap();
    assert_eq!(back, out);
    let ServerMessage::Terminal(TerminalEvent::Output { data, .. }) = back else {
        panic!("not output");
    };
    // Raw bytes survive, invalid UTF-8 included.
    assert_eq!(terminal_input(&data).unwrap(), b"\x1b[1mhi\xff");
    let exited = ServerMessage::Terminal(TerminalEvent::Exited { terminal_id: 7 });
    assert_eq!(
        serde_json::from_str::<ServerMessage>(&exited.to_json()).unwrap(),
        exited
    );
}

#[test]
fn input_is_capped_before_decoding() {
    use base64::Engine as _;
    let ok = base64::engine::general_purpose::STANDARD.encode(vec![b'a'; MAX_TERMINAL_INPUT]);
    assert_eq!(terminal_input(&ok).unwrap().len(), MAX_TERMINAL_INPUT);
    let big = base64::engine::general_purpose::STANDARD.encode(vec![b'a'; MAX_TERMINAL_INPUT + 1]);
    assert!(terminal_input(&big).is_err());
    assert!(terminal_input("not base64!").is_err());
}

#[test]
fn projects_list_their_scripts_by_name_only() {
    let p = Project {
        id: 1,
        name: "app".into(),
        path: "/w/app".into(),
        scripts: vec![ScriptRef {
            id: 4,
            name: "Test".into(),
        }],
        ..Project::default()
    };
    let v = serde_json::to_value(&p).unwrap();
    assert_eq!(v["scripts"], json!([{"id": 4, "name": "Test"}]));
    // Absent from an older server.
    let old: Project =
        serde_json::from_value(json!({"id": 1, "name": "app", "path": "/w/app"})).unwrap();
    assert!(old.scripts.is_empty());
}
