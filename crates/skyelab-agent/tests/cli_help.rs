//! Acceptance (#124): `skyelab --help`, `-h` and `help` are the CLI (never the app's single-instance handoff) and print
//! usage; `skyelab <command> --help` and `skyelab help <command>` print that command's own usage.

use skyelab_agent::mcp::cli::{Command, help, is_cli, parse};

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_owned).collect()
}

fn os(line: &str) -> Vec<std::ffi::OsString> {
    line.split_whitespace().map(Into::into).collect()
}

#[test]
fn help_lines_are_the_cli_not_the_app() {
    for line in [
        "--help",
        "-h",
        "help",
        "--json --help",
        "--account work -h",
        "help thread",
        "help thread start",
        "thread --help",
        "thread start -h",
    ] {
        assert!(is_cli(&os(line)), "{line} reached the app");
        let cli = parse(&words(line)).unwrap_or_else(|e| panic!("{line}: {e}"));
        assert!(matches!(cli.command, Command::Help(_)), "{line}: {cli:?}");
    }
    // A help flag with a stray word or flag is still the CLI (a usage error there), never the app.
    for line in ["--help fly", "-h --verbose", "-h /some/folder"] {
        assert!(is_cli(&os(line)), "{line} reached the app");
        assert!(parse(&words(line)).is_err(), "{line}: a usage error");
    }
    // Still the app: no help word or flag.
    for line in ["", "--json", "/some/folder", "--account thread"] {
        assert!(!is_cli(&os(line)), "{line} became the CLI");
    }
}

#[test]
fn every_command_has_its_own_usage() {
    let all = help(&[]).expect("top level");
    assert!(all.starts_with("Usage: skyelab"), "{all}");
    for (topic, has, lacks) in [
        ("thread start", "--worktree", "thread send"),
        (
            "thread send",
            "thread send <thread> <text|->",
            "thread start",
        ),
        ("thread show", "--follow", "thread wait"),
        ("thread wait", "thread wait <thread>", "--follow"),
        (
            "thread interrupt",
            "thread interrupt <thread>",
            "thread stop",
        ),
        ("thread stop", "thread stop <thread>", "thread start"),
        ("thread list", "--project <id>", "thread start"),
        ("project list", "project list", "thread"),
    ] {
        let line = format!("{topic} --help");
        let cli = parse(&words(&line)).expect("parse");
        let Command::Help(asked) = cli.command else {
            panic!("{line}: not help");
        };
        let text = help(&asked).unwrap_or_else(|e| panic!("{topic}: {e}"));
        assert!(text.contains(has), "{topic}: {text}");
        assert!(!text.contains(lacks), "{topic}: {text}");
        assert_eq!(help(&asked), help(&words(topic)), "same text both ways");
    }
    // `thread --help`: every thread command, no project one.
    let thread = help(&words("thread")).expect("thread");
    assert!(
        thread.contains("thread start") && thread.contains("thread stop"),
        "{thread}"
    );
    assert!(!thread.contains("project list"), "{thread}");
    // A prompt after the command still asks for that command's usage.
    assert_eq!(
        help(&words("thread start hello")),
        help(&words("thread start"))
    );
    assert!(
        help(&words("fly")).is_err(),
        "an unknown topic is a usage error"
    );
}

#[test]
fn help_about_version_is_the_version() {
    for line in ["version --help", "help version", "-h --version"] {
        assert!(is_cli(&os(line)), "{line} reached the app");
        let cli = parse(&words(line)).unwrap_or_else(|e| panic!("{line}: {e}"));
        assert_eq!(cli.command, Command::Version, "{line}");
    }
}
