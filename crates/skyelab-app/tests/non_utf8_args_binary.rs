//! A non-UTF-8 argument never panics at startup (the hook flags are read with `args_os`).
#![cfg(unix)]
use std::os::unix::ffi::OsStrExt as _;

#[test]
fn a_non_utf8_argument_never_panics_at_startup() {
    let home = tempfile::tempdir().expect("throwaway HOME");
    for first in ["mcp", "--codex-pre-tool-hook"] {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_skyelab"))
            .env("HOME", home.path())
            .arg(first)
            .arg(std::ffi::OsStr::from_bytes(b"\xff"))
            .stdin(std::process::Stdio::null())
            .output()
            .expect("run skyelab");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !err.contains("panicked"),
            "{first}: startup panicked: {err}"
        );
    }
}
