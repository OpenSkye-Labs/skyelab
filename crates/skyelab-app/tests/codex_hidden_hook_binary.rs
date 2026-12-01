//! Acceptance (#131): a Codex tool call holding a hidden character asks before it runs in every mode but Full access
//! (quiet by the user's choice, as Claude's hook): the real `skyelab` hook holds the call while SkyeLab shows the ask, Allow once lets it run, and Deny or
//! no answer before the hook's deadline blocks it (a withdrawn ask: `codex_hook_tests`). A plain call never asks.
//! Nothing runs the real `codex`; fake-codex.sh runs the hook as codex does. The hook's socket raises a card only for its own token from
//! inside its own Codex process tree: a caller outside the tree, a wrong token or another thread's token gets no card,
//! and the hook denies.
#![cfg(unix)]

use serde_json::{Value, json};
use skyelab_agent::{Decision, Event, Launch, Mode, Session, start_with_bin};
use skyelab_core::{Account, AccountsConfig, Binding, Provider};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// A Codex thread on fake-codex.sh whose hidden-character hook is the real `skyelab` binary.
struct Rig {
    _tmp: tempfile::TempDir,
    dir: PathBuf,
    account: Account,
    config: AccountsConfig,
}

impl Rig {
    fn home(&self) -> &Path {
        &self.account.config_dir
    }
}

/// A bound Codex folder; the fake runs the real `skyelab` as the hook.
fn rig() -> Rig {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(tmp.path()).expect("canonical");
    let dir = root.join("project");
    std::fs::create_dir(&dir).expect("mkdir");
    let account = Account {
        id: "oai".into(),
        label: "OpenAI".into(),
        provider: Provider::Codex,
        config_dir: root.join("codex-home"),
        gh_config_dir: None,
        ssh_agent: false,
    };
    std::fs::create_dir(&account.config_dir).expect("codex home");
    let exe = std::fs::canonicalize(env!("CARGO_BIN_EXE_skyelab")).expect("canonical");
    std::fs::write(
        account.config_dir.join("fake-hook-exe"),
        exe.to_str().expect("utf-8"),
    )
    .expect("fake-hook-exe");
    let config = AccountsConfig {
        accounts: vec![account.clone()],
        bindings: vec![Binding::new(dir.clone(), "oai".into())],
    };
    Rig {
        _tmp: tmp,
        dir,
        account,
        config,
    }
}

fn start(r: &Rig, prompt: &str, mode: Mode) -> Session {
    let fake =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../skyelab-agent/tests/fixtures/fake-codex.sh");
    let launch = Launch {
        account: &r.account,
        dir: &r.dir,
        resume: None,
        prompt,
        mcp_config: None,
        model: None,
        effort: None,
        attachments: &[],
        mode,
    };
    start_with_bin(&fake, &r.config, &launch).expect("start")
}

/// The next event; the fake's reports (`fake/...`) are events too.
fn next(s: &Session) -> Event {
    s.events()
        .recv_timeout(Duration::from_secs(30))
        .expect("event within 30 s")
}

/// Events until the fake reports `method` (`fake/hook`, `fake/env`): the events before it, and its params.
fn until(s: &Session, method: &str) -> (Vec<Event>, Value) {
    let mut seen = Vec::new();
    loop {
        match next(s) {
            Event::Unknown(v) if v["method"] == method => return (seen, v["params"].clone()),
            e => seen.push(e),
        }
    }
}

/// The first `Permission` ask: its id, tool and input. Panics on the fake's `fake/hook` first: the call ran unasked.
fn ask_of(s: &Session) -> (String, String, Value) {
    loop {
        match next(s) {
            Event::Permission { id, tool, input } => return (id, tool, input),
            Event::Unknown(v) if v["method"] == "fake/hook" => {
                panic!("the hook answered before any ask: {v}")
            }
            _ => {}
        }
    }
}

/// The hook's socket and token, from codex's `-c hooks=...` argument (as the fake reports its args).
fn socket_and_token(env: &Value) -> (String, String) {
    let args = env["args"].as_str().expect("args");
    let rest = args
        .split_once("--codex-pre-tool-hook '")
        .expect("hook command")
        .1;
    let (socket, rest) = rest.split_once("' ").expect("socket");
    let token = rest.split(['"', ' ']).next().expect("token");
    (socket.to_owned(), token.to_owned())
}

/// A hook command line that runs the real `skyelab` against `socket` with `token`.
fn hook_command(socket: &str, token: &str) -> String {
    let exe = std::fs::canonicalize(env!("CARGO_BIN_EXE_skyelab")).expect("canonical");
    format!(
        "'{}' --codex-pre-tool-hook '{socket}' {token}",
        exe.display()
    )
}

#[test]
fn a_hidden_command_asks_outside_full_access_and_allow_once_runs_it() {
    for mode in [Mode::Default, Mode::AcceptEdits, Mode::Plan] {
        let r = rig();
        let mut s = start(&r, "hidden bash", mode);
        let (id, tool, input) = ask_of(&s);
        assert_eq!(tool, "Bash", "{mode:?}");
        assert_eq!(input["command"], "echo hi \u{202e} > ran.txt", "{mode:?}");
        assert!(id.contains("codex-hook-"), "{id}");
        s.answer(&id, Decision::AllowOnce).expect("answer");
        let (events, hook) = until(&s, "fake/hook");
        assert_eq!(hook["blocked"], false, "{mode:?}: allowed once, it runs");
        assert!(
            events.iter().any(|e| matches!(
                e,
                Event::PermissionResolved { id: i, decision: Decision::AllowOnce, .. } if *i == id
            )),
            "{events:?}"
        );
    }
}

#[test]
fn a_thread_allow_for_a_hook_ask_runs_it_once_and_says_so() {
    let r = rig();
    let mut s = start(&r, "hidden bash", Mode::Default);
    let (id, _, _) = ask_of(&s);
    s.answer(&id, Decision::AllowThread).expect("answer");
    let (events, hook) = until(&s, "fake/hook");
    assert_eq!(hook["blocked"], false);
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::PermissionResolved { id: i, decision: Decision::AllowOnce, .. } if *i == id
        )),
        "reported as once: {events:?}"
    );
}

#[test]
fn deny_blocks_a_hidden_command_patch_or_mcp_call() {
    for prompt in ["hidden bash", "hidden patch", "hidden mcp", "hidden name"] {
        let r = rig();
        let mut s = start(&r, prompt, Mode::Default);
        let (id, _, _) = ask_of(&s);
        s.answer(&id, Decision::Deny).expect("answer");
        let (events, hook) = until(&s, "fake/hook");
        assert_eq!(hook["blocked"], true, "{prompt}: denied, it never runs");
        assert!(
            !events.iter().any(|e| matches!(e, Event::Assistant { .. })),
            "{prompt}: no command ran: {events:?}"
        );
    }
}

/// Full access: nothing asks, by the user's choice (as Claude's hook, #129).
#[test]
fn full_access_runs_a_hidden_command_without_a_card() {
    let r = rig();
    let s = start(&r, "hidden bash", Mode::Bypass);
    let (events, hook) = until(&s, "fake/hook");
    assert_eq!(hook["blocked"], false);
    assert!(
        !events.iter().any(|e| matches!(e, Event::Permission { .. })),
        "{events:?}"
    );
}

#[test]
fn a_plain_call_never_asks() {
    let r = rig();
    let s = start(&r, "hidden clean", Mode::Default);
    let (events, hook) = until(&s, "fake/hook");
    assert_eq!(hook["blocked"], false);
    assert!(
        !events.iter().any(|e| matches!(e, Event::Permission { .. })),
        "{events:?}"
    );
}

#[test]
fn an_unanswered_ask_is_denied_at_the_hooks_deadline() {
    let r = rig();
    std::fs::write(r.home().join("fake-hook-deadline-ms"), "500").expect("deadline");
    let s = start(&r, "hidden bash", Mode::Default);
    let _ = ask_of(&s);
    let asked = Instant::now();
    let (_, hook) = until(&s, "fake/hook");
    assert_eq!(hook["blocked"], true, "no answer: denied, never run");
    assert!(
        asked.elapsed() < Duration::from_secs(10),
        "{:?}",
        asked.elapsed()
    );
}

/// A started thread whose first turn ended, and its hook's socket and token.
fn opened(r: &Rig) -> (Session, String, String) {
    let s = start(r, "hi", Mode::Default);
    let (_, env) = until(&s, "fake/env");
    let (socket, token) = socket_and_token(&env);
    loop {
        if matches!(next(&s), Event::Result { .. }) {
            break;
        }
    }
    (s, socket, token)
}

fn no_ask_within(s: &Session, wait: Duration) {
    while let Ok(e) = s.events().recv_timeout(wait) {
        assert!(
            !matches!(e, Event::Permission { .. }),
            "a card was raised: {e:?}"
        );
    }
}

/// Runs "hidden bash" in `s` with the hook command line `command`; the fake's report.
fn hidden_with(r: &Rig, s: &mut Session, command: &str) -> serde_json::Value {
    std::fs::write(r.home().join("fake-hook-cmd"), command).expect("fake-hook-cmd");
    s.send_user_message("hidden bash").expect("send");
    let (events, hook) = until(s, "fake/hook");
    assert!(
        !events.iter().any(|e| matches!(e, Event::Permission { .. })),
        "a card was raised: {events:?}"
    );
    hook
}

#[test]
fn a_caller_outside_codexs_tree_gets_no_card_even_with_the_token() {
    let r = rig();
    let (s, socket, token) = opened(&r);
    let call = json!({ "tool_name": "Bash", "tool_input": { "command": "echo \u{202e}" } });
    assert!(!skyelab_agent::codex_hook::ask(
        Path::new(&socket),
        &token,
        &call,
        Duration::from_secs(3)
    ));
    no_ask_within(&s, Duration::from_millis(500));
}

#[test]
fn a_wrong_token_from_inside_the_tree_gets_no_card() {
    let r = rig();
    let (mut s, socket, token) = opened(&r);
    let wrong: String = token.chars().rev().collect();
    let hook = hidden_with(&r, &mut s, &hook_command(&socket, &wrong));
    assert_eq!(hook["blocked"], true);
}

#[test]
fn another_threads_token_or_socket_gets_no_card() {
    let (ra, rb) = (rig(), rig());
    let (a, a_socket, a_token) = opened(&ra);
    let (mut b, b_socket, _) = opened(&rb);
    // A's token on B's socket: the wrong token.
    let hook = hidden_with(&rb, &mut b, &hook_command(&b_socket, &a_token));
    assert_eq!(hook["blocked"], true);
    // A's socket and token from B's tree: not A's process tree.
    let hook = hidden_with(&rb, &mut b, &hook_command(&a_socket, &a_token));
    assert_eq!(hook["blocked"], true);
    no_ask_within(&a, Duration::from_millis(500));
}
