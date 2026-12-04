//! A Windows machine doesn't serve terminals to other devices (no ConPTY reader for `RawPty` yet): opening one
//! refuses with a message that says so, and never starts a process. The serving daemon sends that message on, so the
//! other machine's pane says why. macOS and Linux are covered by the daemon's `terminals` tests.
#![cfg(windows)]

use skyelab_terminal::{RawPty, SpawnOptions};

#[test]
fn a_windows_machine_refuses_to_serve_a_terminal_and_says_why() {
    let opts = SpawnOptions {
        cwd: std::env::temp_dir(),
        command: Some(("cmd.exe".into(), vec!["/c".into(), "exit".into()])),
        env: Default::default(),
        cols: 80,
        lines: 24,
    };
    let err = RawPty::spawn(opts, |_| panic!("no shell may start"))
        .err()
        .expect("refused");
    assert!(err.to_string().contains("need macOS or Linux"), "{err:#}");
}
