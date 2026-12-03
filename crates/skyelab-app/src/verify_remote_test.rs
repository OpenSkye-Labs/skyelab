use std::collections::HashMap;
use std::ffi::OsString;
use std::path::Path;

use super::{client, daemon};

fn vars(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> + use<> {
    let map: HashMap<String, OsString> = pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), OsString::from(v)))
        .collect();
    move |k| map.get(k).cloned()
}

#[test]
fn unset_changes_nothing() {
    let none = vars(&[]);
    let config = daemon(skyelab_daemon::Config::default(), &none).expect("no vars");
    assert_eq!(config.port, skyelab_protocol::DEFAULT_PORT);
    assert!(client(&none).expect("no vars").is_none());
}

/// The pose itself (hello's minor) is skyelab-daemon's `verify_protocol_minor` test; it holds process-wide.
#[test]
fn sets_the_daemon_port() {
    let set = vars(&[("SKYELAB_VERIFY_DAEMON_PORT", "17287")]);
    let config = daemon(skyelab_daemon::Config::default(), &set).expect("valid");
    assert_eq!(config.port, 17287);
}

#[test]
fn refuses_bad_daemon_values() {
    let newer = (skyelab_protocol::VERSION.minor + 1).to_string();
    for (name, value) in [
        ("SKYELAB_VERIFY_DAEMON_PORT", "0"),
        ("SKYELAB_VERIFY_DAEMON_PORT", "70000"),
        ("SKYELAB_VERIFY_DAEMON_PORT", "port"),
        ("SKYELAB_VERIFY_DAEMON_PORT", ""),
        ("SKYELAB_VERIFY_PROTOCOL_MINOR", "x"),
        ("SKYELAB_VERIFY_PROTOCOL_MINOR", "-1"),
        ("SKYELAB_VERIFY_PROTOCOL_MINOR", newer.as_str()),
    ] {
        let bad = vars(&[(name, value)]);
        assert!(
            daemon(skyelab_daemon::Config::default(), &bad).is_err(),
            "{name}={value:?} must be refused"
        );
    }
}

#[test]
fn refuses_bad_client_values() {
    let dir = tempfile::tempdir().expect("temp dir");
    let missing = dir.path().join("missing.pem");
    let missing = missing.to_str().expect("utf-8 temp path");
    for pairs in [
        vec![(
            "SKYELAB_VERIFY_REMOTE_HOSTS",
            "a.example.ts.net=8.8.8.8:7287",
        )],
        vec![("SKYELAB_VERIFY_REMOTE_HOSTS", "nonsense")],
        vec![
            (
                "SKYELAB_VERIFY_REMOTE_HOSTS",
                "a.example.ts.net=127.0.0.1:17287",
            ),
            ("SKYELAB_VERIFY_REMOTE_CA", missing),
        ],
        vec![("SKYELAB_VERIFY_REMOTE_CA", missing)],
    ] {
        let bad = vars(&pairs);
        assert!(client(&bad).is_err(), "{pairs:?} must be refused");
    }
}

/// The hooks can't steer a release build: the only file that reads their variables is this module, and the
/// module is declared under `cfg(debug_assertions)` (the client's and daemon's hook fields are too).
#[test]
fn hooks_are_debug_only() {
    let app = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let lib = std::fs::read_to_string(app.join("lib.rs")).expect("read lib.rs");
    assert!(
        lib.contains("#[cfg(debug_assertions)]\nmod verify_remote;"),
        "lib.rs must declare verify_remote under cfg(debug_assertions)"
    );
    let crates = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .canonicalize()
        .expect("crates dir");
    let mut readers = Vec::new();
    let mut stack = vec![crates];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).expect("read dir") {
            let path = entry.expect("dir entry").path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if path.is_dir() {
                if name != "target" && !name.starts_with('.') {
                    stack.push(path);
                }
            } else if name.ends_with(".rs") && !name.ends_with("_test.rs") {
                let text = std::fs::read_to_string(&path).expect("read source");
                if [
                    "SKYELAB_VERIFY_REMOTE_",
                    "SKYELAB_VERIFY_DAEMON_PORT",
                    "SKYELAB_VERIFY_PROTOCOL_MINOR",
                ]
                .iter()
                .any(|v| text.contains(&format!("\"{v}")))
                {
                    readers.push(path.canonicalize().expect("source path"));
                }
            }
        }
    }
    assert_eq!(
        readers,
        vec![
            app.join("verify_remote.rs")
                .canonicalize()
                .expect("module path")
        ],
        "only verify_remote.rs may read the remote hook variables"
    );
}
