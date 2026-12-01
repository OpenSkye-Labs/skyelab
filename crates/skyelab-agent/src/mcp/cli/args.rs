//! The `skyelab` CLI's arguments. Global flags (`--account`, `--json`) go anywhere; `--` ends the flags.

use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cli {
    pub account: Option<String>,
    pub json: bool,
    pub command: Command,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// `--help`, `-h` or `help`, with the command words given (`thread start`), empty for the top level.
    Help(Vec<String>),
    /// `--version`, `-V` or `version`.
    Version,
    ProjectList,
    ThreadList {
        project: Option<i64>,
    },
    ThreadStart {
        /// `None`: the current folder.
        project: Option<Project>,
        prompt: Text,
        worktree: bool,
        request_id: Option<String>,
    },
    ThreadSend {
        thread: i64,
        text: Text,
    },
    ThreadShow {
        thread: i64,
        since: i64,
        follow: bool,
        timeout_s: Option<u64>,
    },
    ThreadWait {
        thread: i64,
        timeout_s: Option<u64>,
    },
    ThreadInterrupt {
        thread: i64,
    },
    ThreadStop {
        thread: i64,
    },
}

/// `--project`: all digits is an id, anything else a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Project {
    Id(i64),
    Path(PathBuf),
}

/// A prompt or message: the argument, or stdin for `-`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Text {
    Arg(String),
    Stdin,
}

use crate::mcp::tools::MAX_REQUEST_ID;

/// Flags that take a value, and switches: [`super::is_cli`] skips both to find the command word.
pub(super) const VALUE_FLAGS: [&str; 5] = [
    "--account",
    "--project",
    "--request-id",
    "--since",
    "--timeout",
];
pub(super) const SWITCHES: [&str; 7] = [
    "--json",
    "-h",
    "--help",
    "-V",
    "--version",
    "--worktree",
    "--follow",
];
/// The longest `--timeout`: 30 days.
const MAX_TIMEOUT_S: u64 = 30 * 24 * 3600;

const HEAD: &str = "Usage: skyelab [--account <id>] [--json] <command>\n       skyelab --version";

/// Each command: its words, its arguments and what it does.
const COMMANDS: [(&str, &str, &str); 8] = [
    (
        "project list",
        "",
        "Projects this connection's account may use",
    ),
    (
        "thread list",
        "[--project <id>]",
        "Threads this connection started, newest first",
    ),
    (
        "thread start",
        "[--project <id|path>] [--worktree] [--request-id <s>] <prompt|->",
        "Start a thread (in the current folder's project by default)",
    ),
    ("thread send", "<thread> <text|->", "Send a follow-up"),
    (
        "thread show",
        "<thread> [--since <seq>] [--follow [--timeout <s>]]",
        "Print the thread's text; --follow until its turn ends",
    ),
    (
        "thread wait",
        "<thread> [--timeout <s>]",
        "Wait until its turn ends",
    ),
    ("thread interrupt", "<thread>", "End its running turn"),
    ("thread stop", "<thread>", "Stop its agent"),
];

const FOOT: &str = "\
`-` reads the text from stdin. --json prints the tool's JSON answer. `skyelab <command> --help` shows one command.
Exit codes: 0 ok, 1 failed (or the turn ended in an error), 2 usage, 3 waiting for approval in SkyeLab, 4 not connected or revoked,
5 SkyeLab isn't running, 6 refused by SkyeLab (account rules), 7 timed out.";

/// The usage for the command `words` name (`thread`, `thread start`, a prompt after it is ignored), or all of it for
/// none. Words that name no command are a usage error.
pub fn help(words: &[String]) -> Result<String, String> {
    let given: Vec<&str> = words.iter().map(String::as_str).collect();
    let named = |name: &str| {
        let name: Vec<&str> = name.split(' ').collect();
        // `thread start hello` names `thread start`; `thread` names every thread command.
        given.starts_with(&name) || name.starts_with(&given)
    };
    let picked: Vec<_> = COMMANDS.iter().filter(|(name, ..)| named(name)).collect();
    if picked.is_empty() {
        return Err(format!("unknown command '{}'", given.join(" ")));
    }
    let mut text = format!("{HEAD}\n\n");
    for (name, args, what) in picked {
        let line = format!("{name} {args}");
        if line.len() >= 37 {
            text.push_str(&format!("  {line}\n  {:37}{what}\n", ""));
        } else {
            text.push_str(&format!("  {line:37}{what}\n"));
        }
    }
    text.push('\n');
    text.push_str(FOOT);
    Ok(text)
}

/// Parses the arguments after the program name.
pub fn parse(args: &[String]) -> Result<Cli, String> {
    let mut account = None;
    let mut json = false;
    let mut help = false;
    let mut version = false;
    let mut flags: Vec<(&str, Option<&str>)> = Vec::new();
    let mut words: Vec<&str> = Vec::new();
    let mut it = args.iter().map(String::as_str);
    while let Some(arg) = it.next() {
        match arg {
            "--" => {
                words.extend(it.by_ref());
            }
            "--json" => json = true,
            "-h" | "--help" => help = true,
            "-V" | "--version" => version = true,
            "--account" => account = Some(value(arg, it.next())?.to_owned()),
            "--project" | "--request-id" | "--since" | "--timeout" => {
                flags.push((arg, Some(value(arg, it.next())?)));
            }
            "--worktree" | "--follow" => flags.push((arg, None)),
            "-" => words.push(arg),
            a if a.starts_with('-') => return Err(format!("unknown option '{a}'")),
            a => words.push(a),
        }
    }
    if let Some(("help", rest)) = words.split_first().map(|(w, rest)| (*w, rest)) {
        help = true;
        words = rest.to_vec();
    }
    if help {
        let words: Vec<String> = words.into_iter().map(str::to_owned).collect();
        // Checked here, so `skyelab help fly` is a usage error like `skyelab fly`.
        self::help(&words)?;
        return Ok(Cli {
            account,
            json,
            command: Command::Help(words),
        });
    }
    if version || words.first() == Some(&"version") {
        if words.len() > usize::from(!version) || !flags.is_empty() {
            return Err("--version takes nothing else".into());
        }
        return Ok(Cli {
            account,
            json,
            command: Command::Version,
        });
    }
    let command = command(&words, &flags)?;
    Ok(Cli {
        account,
        json,
        command,
    })
}

fn value<'a>(flag: &str, next: Option<&'a str>) -> Result<&'a str, String> {
    next.filter(|v| *v == "-" || !v.starts_with("--"))
        .ok_or_else(|| format!("{flag} needs a value"))
}

fn command(words: &[&str], flags: &[(&str, Option<&str>)]) -> Result<Command, String> {
    let allow = |ok: &[&str]| -> Result<(), String> {
        match flags.iter().find(|(f, _)| !ok.contains(f)) {
            Some((f, _)) => Err(format!("{f} doesn't go with this command")),
            None => Ok(()),
        }
    };
    let flag = |name: &str| {
        flags
            .iter()
            .rev()
            .find(|(f, _)| *f == name)
            .map(|(_, v)| *v)
    };
    let opt = |name: &str| flag(name).flatten();
    let thread = |w: Option<&&str>| {
        w.ok_or("which thread? give its id".to_owned())
            .and_then(|w| id(w, "thread id"))
    };
    let timeout = || opt("--timeout").map(seconds).transpose();
    match words {
        ["project", "list"] => {
            allow(&[])?;
            Ok(Command::ProjectList)
        }
        ["thread", "list"] => {
            allow(&["--project"])?;
            Ok(Command::ThreadList {
                project: opt("--project").map(|p| id(p, "project id")).transpose()?,
            })
        }
        ["thread", "start", rest @ ..] => {
            allow(&["--project", "--worktree", "--request-id"])?;
            let request_id = opt("--request-id").map(str::to_owned);
            if request_id
                .as_ref()
                .is_some_and(|r| r.is_empty() || r.chars().count() > MAX_REQUEST_ID)
            {
                return Err(format!(
                    "--request-id must be 1 to {MAX_REQUEST_ID} characters"
                ));
            }
            Ok(Command::ThreadStart {
                project: opt("--project").map(project).transpose()?,
                prompt: text(rest, "prompt")?,
                worktree: flag("--worktree").is_some(),
                request_id,
            })
        }
        ["thread", "send", rest @ ..] => {
            allow(&[])?;
            Ok(Command::ThreadSend {
                thread: thread(rest.first())?,
                text: text(rest.get(1..).unwrap_or_default(), "text")?,
            })
        }
        ["thread", "show", rest @ ..] if rest.len() <= 1 => {
            allow(&["--since", "--follow", "--timeout"])?;
            if flag("--follow").is_none() && flag("--timeout").is_some() {
                return Err("--timeout goes with --follow".into());
            }
            Ok(Command::ThreadShow {
                thread: thread(rest.first())?,
                since: opt("--since")
                    .map(|s| {
                        s.parse::<i64>()
                            .ok()
                            .filter(|n| *n >= 0)
                            .ok_or("--since must be a number from 0")
                    })
                    .transpose()?
                    .unwrap_or(0),
                follow: flag("--follow").is_some(),
                timeout_s: timeout()?,
            })
        }
        ["thread", "wait", rest @ ..] if rest.len() <= 1 => {
            allow(&["--timeout"])?;
            Ok(Command::ThreadWait {
                thread: thread(rest.first())?,
                timeout_s: timeout()?,
            })
        }
        ["thread", "interrupt", rest @ ..] if rest.len() <= 1 => {
            allow(&[])?;
            Ok(Command::ThreadInterrupt {
                thread: thread(rest.first())?,
            })
        }
        ["thread", "stop", rest @ ..] if rest.len() <= 1 => {
            allow(&[])?;
            Ok(Command::ThreadStop {
                thread: thread(rest.first())?,
            })
        }
        [] => Err("no command".into()),
        other => Err(format!("unknown command '{}'", other.join(" "))),
    }
}

fn id(word: &str, what: &str) -> Result<i64, String> {
    word.parse::<i64>()
        .ok()
        .filter(|n| *n > 0)
        .ok_or_else(|| format!("'{word}' isn't a {what} (a positive number)"))
}

fn seconds(word: &str) -> Result<u64, String> {
    word.parse::<u64>()
        .ok()
        .filter(|n| (1..=MAX_TIMEOUT_S).contains(n))
        .ok_or_else(|| format!("--timeout must be a whole number of seconds from 1 to {MAX_TIMEOUT_S}, not '{word}'"))
}

fn project(word: &str) -> Result<Project, String> {
    if word.bytes().all(|b| b.is_ascii_digit()) {
        id(word, "project id").map(Project::Id)
    } else {
        Ok(Project::Path(PathBuf::from(word)))
    }
}

fn text(words: &[&str], what: &str) -> Result<Text, String> {
    match words {
        ["-"] => Ok(Text::Stdin),
        [""] => Err(format!("the {what} is empty")),
        [t] => Ok(Text::Arg((*t).to_owned())),
        [] => Err(format!(
            "give the {what} as one argument (quote it), or - to read it from stdin"
        )),
        _ => Err(format!("give the {what} as one argument: quote it")),
    }
}
