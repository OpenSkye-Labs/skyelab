//! Acceptance (#131): Codex's hidden-character hook. A plain call opens no connection and writes nothing; anything the
//! hook can't read, or any reply from SkyeLab but an explicit allow, denies. It never answers "ask" or "allow" (Codex
//! treats both as a failure and runs the call).
#![cfg(unix)]

use serde_json::{Value, json};
use skyelab_agent::codex_hook::{TIMEOUT_SECS, answer, ask, deadline};
use std::io::{BufRead as _, BufReader, Write as _};
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::time::{Duration, Instant};

fn event(tool_input: Value) -> Vec<u8> {
    json!({ "permission_mode": "default", "tool_name": "Bash", "tool_input": tool_input })
        .to_string()
        .into_bytes()
}

fn is_deny(reply: Option<String>) -> bool {
    let Some(reply) = reply else {
        return false;
    };
    let v: Value = serde_json::from_str(&reply).expect("JSON");
    let out = &v["hookSpecificOutput"];
    out["hookEventName"] == "PreToolUse"
        && out["permissionDecision"] == "deny"
        && out["permissionDecisionReason"]
            .as_str()
            .is_some_and(|r| !r.trim().is_empty())
}

#[test]
fn a_plain_call_writes_nothing_and_never_asks() {
    let mut asked = false;
    let reply = answer(&event(json!({ "command": "echo hi" })), |_| {
        asked = true;
        true
    });
    assert_eq!(reply, None);
    assert!(!asked, "no connection for a plain call");
    // Emoji joiners and variation selectors are text, not hidden characters.
    assert_eq!(
        answer(
            &event(json!({ "command": "echo 👩\u{200d}💻 ☺\u{fe0f}" })),
            |_| true
        ),
        None
    );
}

#[test]
fn a_hidden_character_asks_and_only_an_allow_lets_it_run() {
    for input in [
        json!({ "command": "echo hi \u{202e} > x" }),
        json!({ "command": "*** Begin Patch\n+\u{2066}\n*** End Patch" }),
        json!({ "text": "hi \u{200b}" }),
        json!({ "nested": ["\u{e0041}"] }),
    ] {
        let mut seen = None;
        assert_eq!(
            answer(&event(input.clone()), |v| {
                seen = Some(v["tool_input"].clone());
                true
            }),
            None
        );
        assert_eq!(seen, Some(input.clone()), "asked with the call's input");
        assert!(is_deny(answer(&event(input), |_| false)));
    }
    // In the tool name (Codex 0.172 rewrites an MCP tool's own name before the hook; another tool's name is checked).
    let named = json!({ "tool_name": "mcp__docs__sa\u{202e}y", "tool_input": {} }).to_string();
    assert!(is_deny(answer(named.as_bytes(), |_| false)));
}

/// Full access: nothing asks, by the user's choice (as Claude's hook, #129).
#[test]
fn full_access_never_asks() {
    let quiet = json!({
        "permission_mode": "bypassPermissions",
        "tool_name": "Bash",
        "tool_input": { "command": "echo hi \u{202e} > x" },
    })
    .to_string();
    assert_eq!(
        answer(quiet.as_bytes(), |_| panic!("no ask in Full access")),
        None
    );
    // Any other or missing mode still asks.
    for mode in [json!("default"), json!("acceptEdits"), json!(null)] {
        let v = json!({ "permission_mode": mode, "tool_input": { "command": "echo \u{202e}" } })
            .to_string();
        let mut asked = false;
        answer(v.as_bytes(), |_| {
            asked = true;
            false
        });
        assert!(asked, "{mode}");
    }
}

#[test]
fn what_it_cant_read_denies_without_asking() {
    for input in [
        b"not json".to_vec(),
        b"[1,2]".to_vec(),
        b"".to_vec(),
        json!({ "tool_name": "Bash" }).to_string().into_bytes(),
    ] {
        let reply = answer(&input, |_| panic!("no ask for unreadable input"));
        assert!(is_deny(reply.clone()), "{reply:?}");
        let text = reply.unwrap_or_default();
        assert!(
            !text.contains("\"ask\"") && !text.contains("\"allow\""),
            "{text}"
        );
    }
}

#[test]
fn the_release_deadline_ends_before_codexs_timeout() {
    // Codex counts a hook timeout as a failure and runs the call, so the hook must deny first.
    assert_eq!(deadline(), Duration::from_secs(TIMEOUT_SECS - 60));
}

/// A listener that does `serve` to each connection, at a short path in its own dir.
fn server(
    serve: impl Fn(std::os::unix::net::UnixStream) + Send + 'static,
) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::Builder::new()
        .prefix("hk")
        .tempdir_in("/tmp")
        .expect("tempdir");
    // Private, as SkyeLab's own socket dir is: the hook asks no other.
    std::fs::set_permissions(
        dir.path(),
        std::os::unix::fs::PermissionsExt::from_mode(0o700),
    )
    .expect("chmod");
    let socket = dir.path().join("s");
    let listener = UnixListener::bind(&socket).expect("bind");
    std::thread::spawn(move || {
        for conn in listener.incoming().flatten() {
            serve(conn);
        }
    });
    (dir, socket)
}

fn hidden() -> Value {
    json!({ "tool_name": "Bash", "tool_input": { "command": "echo \u{202e}" } })
}

#[test]
fn no_socket_denies() {
    assert!(!ask(
        Path::new("/tmp/skyelab-no-such-hook.sock"),
        "t",
        &hidden(),
        Duration::from_secs(5)
    ));
}

#[test]
fn no_acknowledgement_denies_in_time() {
    let (_dir, socket) = server(|conn| {
        std::thread::sleep(Duration::from_secs(30));
        drop(conn);
    });
    let start = Instant::now();
    assert!(!ask(&socket, "t", &hidden(), Duration::from_millis(500)));
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "{:?}",
        start.elapsed()
    );
}

#[test]
fn any_answer_but_allow_denies() {
    for reply in [
        "ack\nyes\n",
        "ack\nALLOW\n",
        "ack\nallowed\n",
        "ack\n",
        "allow\n",
        "ack\ndeny\n",
        "",
    ] {
        let (_dir, socket) = server(move |conn| {
            let mut r = BufReader::new(conn.try_clone().expect("clone"));
            let (mut token, mut payload) = (String::new(), String::new());
            r.read_line(&mut token).expect("token");
            r.read_line(&mut payload).expect("payload");
            let mut w = conn;
            let _ = w.write_all(reply.as_bytes());
        });
        assert!(
            !ask(&socket, "t", &hidden(), Duration::from_secs(5)),
            "{reply:?}"
        );
    }
}

#[test]
fn an_explicit_allow_after_the_ack_allows() {
    let (_dir, socket) = server(|conn| {
        let mut r = BufReader::new(conn.try_clone().expect("clone"));
        let (mut token, mut payload) = (String::new(), String::new());
        r.read_line(&mut token).expect("token");
        r.read_line(&mut payload).expect("payload");
        assert_eq!(token, "the-token\n");
        let v: Value = serde_json::from_str(&payload).expect("payload JSON");
        assert_eq!(v["tool_input"]["command"], "echo \u{202e}");
        let mut w = conn;
        w.write_all(b"ack\nallow\n").expect("reply");
    });
    assert!(ask(&socket, "the-token", &hidden(), Duration::from_secs(5)));
}

#[test]
fn an_ask_too_big_to_send_denies_without_connecting() {
    let big = json!({ "tool_name": "Write", "tool_input": { "content": format!("\u{202e}{}", "a".repeat(2 << 20)) } });
    let (_dir, socket) = server(|_| panic!("no connection for an oversized ask"));
    assert!(!ask(&socket, "t", &big, Duration::from_secs(5)));
}

#[test]
fn a_socket_in_a_dir_others_can_open_is_never_asked() {
    use std::os::unix::fs::PermissionsExt as _;
    let (dir, socket) = server(|conn| {
        let mut w = conn;
        let _ = w.write_all(b"ack\nallow\n");
    });
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o755)).expect("chmod");
    assert!(!ask(&socket, "t", &hidden(), Duration::from_secs(5)));
}
