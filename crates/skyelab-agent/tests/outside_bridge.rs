//! Criterion 16: the bridge's discovery skips endpoint files that aren't the app's own (a symlink, not 0600), and a
//! server that can't prove it knows the token's hash never receives the token.
#![cfg(unix)]

use serde_json::{Value, json};
use skyelab_agent::mcp::bridge;
use std::io::{BufRead as _, BufReader, Write as _};
use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;

/// A fake app at `<runs>/<pid>/` (this test's own parent pid is alive and isn't the bridge's) answering the
/// handshake with `proof`. Returns what the bridge sent after the proof, if anything.
fn fake_app(runs: &Path, proof: &'static str) -> std::thread::JoinHandle<Option<String>> {
    let run = runs.join(std::os::unix::process::parent_id().to_string());
    std::fs::create_dir_all(&run).expect("run dir");
    std::fs::set_permissions(&run, std::fs::Permissions::from_mode(0o700)).expect("0700");
    let sock = run.join("mcp.sock");
    let listener = UnixListener::bind(&sock).expect("bind");
    let endpoint = run.join("endpoint");
    std::fs::write(&endpoint, sock.to_str().expect("utf-8")).expect("endpoint");
    std::fs::set_permissions(&endpoint, std::fs::Permissions::from_mode(0o600)).expect("0600");
    std::thread::spawn(move || {
        let (conn, _) = listener.accept().ok()?;
        let mut reader = BufReader::new(conn.try_clone().ok()?);
        let mut hello = String::new();
        reader.read_line(&mut hello).ok()?;
        let mut w = conn;
        writeln!(w, "proof {proof}").ok()?;
        let mut next = String::new();
        reader.read_line(&mut next).ok()?;
        Some(next)
    })
}

fn first_call(runs: &Path, data: &Path) -> (bool, String) {
    let (ours, theirs) = UnixStream::pair().expect("pair");
    let (runs, data) = (runs.to_path_buf(), data.to_path_buf());
    let input = theirs.try_clone().expect("clone");
    std::thread::spawn(move || {
        bridge::run(&runs, &data, Some("skyc_0123456789abcdef"), input, theirs)
    });
    let mut w = ours.try_clone().expect("clone");
    let mut r = BufReader::new(ours);
    for msg in [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{}}}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"list_projects","arguments":{}}}),
    ] {
        writeln!(w, "{msg}").expect("send");
    }
    let mut line = String::new();
    r.read_line(&mut line).expect("initialize answer");
    line.clear();
    r.read_line(&mut line).expect("call answer");
    let v: Value = serde_json::from_str(&line).expect("json");
    (
        v["result"]["isError"].as_bool().unwrap_or(true),
        v["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
    )
}

fn with_token(data: &Path) {
    let dir = data.join("outside");
    std::fs::create_dir_all(&dir).expect("mkdir");
    std::fs::write(
        dir.join("skyc_0123456789abcdef.token"),
        "skyc_".to_owned() + &"a".repeat(64),
    )
    .expect("token");
}

#[test]
fn a_server_with_a_wrong_proof_never_gets_the_token() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let (runs, data) = (tmp.path().join("run"), tmp.path().to_path_buf());
    with_token(&data);
    let app = fake_app(&runs, "00");
    let (err, text) = first_call(&runs, &data);
    assert!(err, "{text}");
    let sent = app.join().expect("joined").unwrap_or_default();
    assert!(
        !sent.contains("skyc_"),
        "the token went to a server that couldn't prove itself: {sent:?}"
    );
}

#[test]
fn endpoint_files_that_are_symlinks_or_open_are_skipped() {
    for case in ["symlink", "mode"] {
        let tmp = tempfile::tempdir().expect("tempdir");
        let (runs, data) = (tmp.path().join("run"), tmp.path().to_path_buf());
        with_token(&data);
        let _app = fake_app(&runs, "00");
        let run = runs.join(std::os::unix::process::parent_id().to_string());
        let endpoint = run.join("endpoint");
        match case {
            "symlink" => {
                let real = tmp.path().join("elsewhere");
                std::fs::rename(&endpoint, &real).expect("move");
                std::os::unix::fs::symlink(&real, &endpoint).expect("symlink");
            }
            _ => std::fs::set_permissions(&endpoint, std::fs::Permissions::from_mode(0o644))
                .expect("0644"),
        }
        let (err, text) = first_call(&runs, &data);
        assert!(err && text.contains("isn't running"), "{case}: {text}");
    }
}
