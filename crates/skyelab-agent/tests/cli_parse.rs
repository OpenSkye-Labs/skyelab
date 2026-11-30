//! Criteria 2 and 15: the `skyelab` CLI's argument parsing, its tool-error exit codes, and the output cleaning that
//! keeps thread text from driving the terminal.

use skyelab_agent::mcp::cli::{Cli, Command, Project, Text, classify, clean, exit, parse};
use skyelab_agent::mcp::outside::{GONE, REVOKED, WAITING};
use std::path::PathBuf;

fn args(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_owned).collect()
}

fn ok(line: &str) -> Cli {
    parse(&args(line)).unwrap_or_else(|e| panic!("{line}: {e}"))
}

#[test]
fn every_command_parses() {
    assert_eq!(ok("project list").command, Command::ProjectList);
    assert_eq!(
        ok("thread list").command,
        Command::ThreadList { project: None }
    );
    assert_eq!(
        ok("thread list --project 4").command,
        Command::ThreadList { project: Some(4) }
    );
    assert_eq!(
        ok("thread start --project 12 --worktree --request-id r1 hello").command,
        Command::ThreadStart {
            project: Some(Project::Id(12)),
            prompt: Text::Arg("hello".into()),
            worktree: true,
            request_id: Some("r1".into()),
        }
    );
    assert_eq!(
        ok("thread start --project ./x -").command,
        Command::ThreadStart {
            project: Some(Project::Path(PathBuf::from("./x"))),
            prompt: Text::Stdin,
            worktree: false,
            request_id: None,
        }
    );
    assert_eq!(
        ok("thread send 8 more").command,
        Command::ThreadSend {
            thread: 8,
            text: Text::Arg("more".into())
        }
    );
    assert_eq!(
        ok("thread send 8 -").command,
        Command::ThreadSend {
            thread: 8,
            text: Text::Stdin
        }
    );
    assert_eq!(
        ok("thread show 8").command,
        Command::ThreadShow {
            thread: 8,
            since: 0,
            follow: false,
            timeout_s: None
        }
    );
    assert_eq!(
        ok("thread show 8 --since 3 --follow --timeout 9").command,
        Command::ThreadShow {
            thread: 8,
            since: 3,
            follow: true,
            timeout_s: Some(9)
        }
    );
    assert_eq!(
        ok("thread wait 8 --timeout 30").command,
        Command::ThreadWait {
            thread: 8,
            timeout_s: Some(30)
        }
    );
    assert_eq!(
        ok("thread wait 8").command,
        Command::ThreadWait {
            thread: 8,
            timeout_s: None
        }
    );
    assert_eq!(
        ok("thread interrupt 8").command,
        Command::ThreadInterrupt { thread: 8 }
    );
    assert_eq!(
        ok("thread stop 8").command,
        Command::ThreadStop { thread: 8 }
    );
}

#[test]
fn global_flags_go_anywhere() {
    let cli = ok("--account work thread list --json");
    assert_eq!(cli.account.as_deref(), Some("work"));
    assert!(cli.json);
    let cli = ok("thread list");
    assert_eq!(cli.account, None);
    assert!(!cli.json);
}

#[test]
fn a_prompt_with_spaces_stays_one_argument() {
    let cli = parse(&["thread".into(), "start".into(), "fix the test".into()]).expect("parse");
    assert_eq!(
        cli.command,
        Command::ThreadStart {
            project: None,
            prompt: Text::Arg("fix the test".into()),
            worktree: false,
            request_id: None,
        }
    );
}

#[test]
fn bad_input_is_a_usage_error() {
    for bad in [
        "",
        "thread",
        "thread fly 8",
        "project remove 1",
        "thread show abc",
        "thread show -3",
        "thread show",
        "thread wait 8 --timeout 0",
        "thread wait 8 --timeout x",
        "thread list --project x",
        "thread start",
        "thread send 8",
        "thread stop 8 --force",
        "--account",
        "thread list --bogus",
    ] {
        assert!(parse(&args(bad)).is_err(), "{bad:?} parsed");
    }
    let empty = parse(&["thread".into(), "start".into(), "".into()]);
    assert!(empty.is_err(), "an empty prompt");
}

#[test]
fn exit_codes_are_distinct() {
    let all = [
        exit::OK,
        exit::FAILED,
        exit::USAGE,
        exit::WAITING,
        exit::NOT_CONNECTED,
        exit::NOT_RUNNING,
        exit::REFUSED,
        exit::TIMED_OUT,
    ];
    assert_eq!(all, [0, 1, 2, 3, 4, 5, 6, 7]);
}

#[test]
fn tool_errors_map_to_exit_codes() {
    assert_eq!(classify(WAITING), exit::WAITING);
    assert_eq!(classify(GONE), exit::NOT_CONNECTED);
    assert_eq!(classify(REVOKED), exit::NOT_CONNECTED);
    assert_eq!(
        classify(
            "that project's folder isn't bound to an account; SkyeLab never picks one, so nothing was started"
        ),
        exit::REFUSED
    );
    assert_eq!(
        classify("thread_id must be a positive integer"),
        exit::REFUSED
    );
}

const NASTY: &str = "a\x1b]52;c;ZWNobyBoaQ==\x07b\x1b[2Kc\rd\u{9b}31me\x7ff\u{202e}g\u{2066}h\n\ti";

#[test]
fn human_output_has_no_terminal_controls() {
    let out = clean(NASTY, false);
    for bad in [
        '\x1b', '\x07', '\r', '\u{9b}', '\x7f', '\u{202e}', '\u{2066}',
    ] {
        assert!(!out.contains(bad), "{bad:?} in {out:?}");
    }
    assert!(out.contains("\n\ti"), "newline and tab survive: {out:?}");
    assert!(out.contains('a') && out.contains('h'), "{out:?}");
}

#[test]
fn json_output_escapes_controls_and_stays_json() {
    let line = serde_json::json!({"title": NASTY}).to_string();
    let out = clean(&line, true);
    for bad in [
        '\x1b', '\x07', '\r', '\u{9b}', '\x7f', '\u{202e}', '\u{2066}',
    ] {
        assert!(!out.contains(bad), "{bad:?} in {out:?}");
    }
    let back: serde_json::Value = serde_json::from_str(&out).expect("still JSON");
    assert_eq!(back["title"], NASTY, "the value round-trips");
}

#[test]
fn only_thread_and_project_commands_are_the_cli() {
    let os = |line: &str| -> Vec<std::ffi::OsString> {
        line.split_whitespace().map(Into::into).collect()
    };
    for yes in [
        "thread list",
        "project list",
        "--json thread list",
        "--account work --json project list",
        "--project 3 thread list",
        "--help thread list",
        "--worktree thread start x",
        "--timeout 5 thread wait 8",
    ] {
        assert!(skyelab_agent::mcp::cli::is_cli(&os(yes)), "{yes}");
    }
    for no in [
        "",
        "mcp --client x",
        "--mcp-proxy",
        "--account thread",
        "/some/folder",
        "--json",
    ] {
        assert!(!skyelab_agent::mcp::cli::is_cli(&os(no)), "{no}");
    }
}

#[test]
fn values_that_would_overflow_are_usage_errors() {
    for bad in [
        "thread wait 8 --timeout 18446744073709551615",
        "thread start --project 9223372036854775808 x",
        "thread show 8 --timeout 3",
    ] {
        assert!(parse(&args(bad)).is_err(), "{bad:?} parsed");
    }
    assert!(
        parse(&args("thread wait 8 --timeout 2592000")).is_ok(),
        "30 days is fine"
    );
}

#[test]
fn only_the_exact_texts_map_to_their_codes() {
    assert_eq!(classify(&format!("thread 4: {WAITING}")), exit::REFUSED);
}

#[test]
fn zero_width_and_line_separators_are_cleaned_too() {
    let out = clean("a\u{200b}b\u{200f}c\u{2028}d\u{061c}e\u{feff}f", false);
    for bad in ['\u{200b}', '\u{200f}', '\u{2028}', '\u{061c}', '\u{feff}'] {
        assert!(!out.contains(bad), "{bad:?} in {out:?}");
    }
}
