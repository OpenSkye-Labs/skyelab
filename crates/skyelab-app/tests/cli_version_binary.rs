//! Acceptance (#158): `skyelab --version`, `-V` and `version` are the CLI, never the app. The binary's answer is
//! `cli_binary.rs`'s `version_prints_and_never_reaches_skyelab`.

use skyelab_agent::mcp::cli::{Command, is_cli, parse};

const LINES: [&[&str]; 5] = [
    &["--version"],
    &["-V"],
    &["version"],
    &["--json", "--version"],
    &["--account", "work", "-V"],
];

#[test]
fn version_lines_are_the_cli() {
    for line in LINES {
        let os: Vec<std::ffi::OsString> = line.iter().map(Into::into).collect();
        assert!(is_cli(&os), "{line:?} reached the app");
        let words: Vec<String> = line.iter().map(|w| (*w).to_owned()).collect();
        let cli = parse(&words).unwrap_or_else(|e| panic!("{line:?}: {e}"));
        assert_eq!(cli.command, Command::Version, "{line:?}");
    }
}
