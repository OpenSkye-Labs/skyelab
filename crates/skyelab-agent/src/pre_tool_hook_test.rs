use super::{answer, hook_command, settings};
use serde_json::{Value, json};
use std::path::Path;

fn asks(reply: Option<String>) -> bool {
    reply.is_some_and(|r| {
        let v: Value = serde_json::from_str(&r).expect("json");
        v["hookSpecificOutput"]["permissionDecision"] == "ask"
            && v["hookSpecificOutput"]["hookEventName"] == "PreToolUse"
    })
}

fn call(input: Value) -> Vec<u8> {
    json!({"hook_event_name": "PreToolUse", "tool_name": "Bash", "tool_input": input})
        .to_string()
        .into_bytes()
}

#[test]
fn a_hidden_character_anywhere_in_the_input_asks() {
    for input in [
        json!({"command": "echo \"abc\u{202E}def-gnp.exe\""}),
        json!({"command": "ls", "description": "x\u{2066}"}),
        json!({"file_path": "/a", "content": "ok\u{200B}"}),
        json!({"edits": [{"old_string": "a", "new_string": "b\u{FEFF}"}]}),
        json!({"k\u{202E}": 1}),
    ] {
        assert!(asks(answer(&call(input.clone()))), "{input}");
    }
}

#[test]
fn a_clean_call_gets_no_opinion() {
    assert_eq!(answer(&call(json!({"command": "echo hi"}))), None);
    assert_eq!(answer(&call(json!({"command": "echo مرحبا שלום"}))), None);
    assert_eq!(answer(&call(json!({}))), None);
}

#[test]
fn anything_unreadable_asks_and_nothing_ever_allows() {
    for bad in [
        &b""[..],
        b"not json",
        b"[1,2]",
        b"\"str\"",
        b"{\"tool_input\":",
    ] {
        assert!(asks(answer(bad)), "{:?}", String::from_utf8_lossy(bad));
    }
    for input in [
        json!({"command": "echo hi"}),
        json!({"command": "a\u{202E}b"}),
    ] {
        if let Some(r) = answer(&call(input)) {
            assert!(!r.contains("\"allow\""), "never allows: {r}");
        }
    }
}

#[test]
fn the_hook_command_is_the_exe_as_one_quoted_word() {
    let s = settings(Path::new("/Apps/Sky Lab/it's/skyelab")).expect("settings");
    assert_eq!(
        s["PreToolUse"][0]["hooks"][0]["command"],
        r"'/Apps/Sky Lab/it'\''s/skyelab' --pre-tool-hook"
    );
    assert_eq!(s["PreToolUse"][0]["matcher"], "*");
    assert!(
        settings(Path::new("/a\nb/skyelab")).is_none(),
        "a control character refuses"
    );
}

#[test]
fn full_access_keeps_quiet_and_every_other_mode_asks() {
    let input = |mode: Option<&str>| {
        let mut v = json!({"tool_name": "Bash", "tool_input": {"command": "echo a\u{202E}b"}});
        if let Some(m) = mode {
            v["permission_mode"] = json!(m);
        }
        v.to_string().into_bytes()
    };
    assert_eq!(answer(&input(Some("bypassPermissions"))), None);
    for mode in [
        Some("default"),
        Some("plan"),
        Some("acceptEdits"),
        Some("dontAsk"),
        None,
    ] {
        assert!(asks(answer(&input(mode))), "{mode:?}");
    }
}

#[test]
fn a_windows_path_loses_its_verbatim_prefix_and_backslashes() {
    assert_eq!(
        hook_command(r"\\?\C:\Users\dev\AppData\Local\SkyeLab\skyelab.exe", true).as_deref(),
        Some("C:/Users/dev/AppData/Local/SkyeLab/skyelab.exe --pre-tool-hook")
    );
    assert_eq!(
        hook_command(r"C:\Program Files\SkyeLab\skyelab.exe", true).as_deref(),
        Some("'C:/Program Files/SkyeLab/skyelab.exe' --pre-tool-hook"),
        "a space keeps the bash quoting"
    );
    assert_eq!(
        hook_command("/Apps/skyelab", false).as_deref(),
        Some("'/Apps/skyelab' --pre-tool-hook"),
        "always quoted off Windows"
    );
}
