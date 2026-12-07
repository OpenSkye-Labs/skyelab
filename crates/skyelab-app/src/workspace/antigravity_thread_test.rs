//! Acceptance: a project bound to an Antigravity account runs threads with `AntigravityBin` under `GEMINI_HOME`,
//! lists Antigravity models/efforts (including Claude-named models) in the composer picker, and supports handoff.
//! It can't steer (#328), so a follow-up sent while its turn runs waits in the composer's queue, where a stop pauses
//! it, instead of in ACP's own queue, which would send it as soon as the stop lands.
#![cfg(unix)]

use super::thread::ThreadView;
use super::thread_extras::handoff::{ContinueInAntigravity, ContinueInClaude, HandOffThread};
use super::thread_model::{Item, Record};
use super::*;
use crate::test_wait::wait_until;
use gpui::{TestAppContext, VisualTestContext};
use skyelab_core::{Account, Binding, Provider};
use skyelab_store::Store;
use std::sync::{Arc, Mutex};

fn fake_antigravity() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../skyelab-agent/tests/fixtures/fake-antigravity.sh")
}

#[gpui::test]
fn antigravity_thread_streams_lists_models_and_hands_off(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    cx.update(|cx| {
        crate::settings::init(cx);
        skyelab_terminal::init(cx);
        init(cx);
        cx.set_global(AntigravityBin(fake_antigravity()));
    });
    let home = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(home.path()).expect("canonicalize");
    let project = root.join("demo");
    std::fs::create_dir_all(&project).expect("project dir");
    let gemini_home = root.join(".antigravity-work");
    std::fs::create_dir_all(&gemini_home).expect("gemini_home");
    std::fs::write(gemini_home.join("fake-login"), "me@example.com\n").expect("login");

    let accounts_path = root.join("accounts.toml");
    let mut config = AccountsConfig::default();
    config
        .add_account(Account {
            id: "agy".into(),
            label: "Antigravity".into(),
            provider: Provider::Antigravity,
            config_dir: gemini_home.clone(),
            gh_config_dir: None,
            ssh_agent: false,
        })
        .expect("add agy");
    config
        .add_account(Account {
            id: "acme".into(),
            label: "Acme".into(),
            provider: Provider::Claude,
            config_dir: root.join(".claude-acme"),
            gh_config_dir: None,
            ssh_agent: false,
        })
        .expect("add claude");
    config
        .add_binding(Binding::new(project.clone(), "agy".into()))
        .expect("bind");
    config.save(&accounts_path).expect("save");

    let store: SharedStore = Arc::new(Mutex::new(Store::open_in_memory().expect("store")));
    let backend = Backend {
        store: store.clone(),
        claude_bin: root.join("no-such-claude"),
    };
    let (ws, cx) = cx.add_window_view(|window, cx| {
        let ws = Workspace::new(
            root.clone(),
            Some(accounts_path.clone()),
            config.clone(),
            None,
            backend,
            window,
            cx,
        );
        window.focus(&ws.focus, cx);
        ws
    });
    ws.update(cx, |ws, cx| ws.add_project(project.clone(), cx));
    wait_until(cx, "project stored", |cx| {
        ws.read_with(cx, |ws, _| !ws.projects.is_empty())
    });
    let id = ws.read_with(cx, |ws, _| ws.projects[0].id);
    cx.dispatch_action(SelectProject { id });
    cx.run_until_parked();
    cx.dispatch_action(NewThread);
    cx.run_until_parked();

    let thread: Entity<ThreadView> = ws
        .read_with(cx, |ws, _| ws.open_threads.last().cloned())
        .expect("thread tab");

    // Composer picker lists Antigravity models (including claude-sonnet-4-5) and efforts.
    thread.update_in(cx, |t, window, cx| t.toggle_picker(window, cx));
    wait_until(cx, "antigravity models listed", |cx| {
        thread.read_with(cx, |t, _| {
            matches!(&t.composer.antigravity_models, Some(Ok(l)) if l.len() == 3)
        })
    });
    thread.update(cx, |t, cx| t.close_picker(cx));

    // Send prompt and confirm reply streams under GEMINI_HOME.
    thread.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.simulate_keystrokes("h i");
    cx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-enter"
    } else {
        "ctrl-enter"
    });
    wait_until(cx, "antigravity reply", |cx| {
        thread.read_with(cx, |t, _| {
            assert_eq!(t.error, None, "thread errored");
            t.items.iter().any(|i| matches!(i, Item::Done { .. }))
        })
    });
    let (row, items, provider) = thread.read_with(cx, |t, _| {
        (
            t.thread.clone().expect("row"),
            t.items.clone(),
            t.provider(),
        )
    });
    assert_eq!(row.account_id, "agy");
    assert_eq!(row.agent_session_id.as_deref(), Some("acp_sess_fake"));
    assert_eq!(provider, Some(Provider::Antigravity));
    assert!(
        items
            .iter()
            .any(|i| matches!(i, Item::Text(t) if t == "Hello from fake Antigravity."))
    );

    // Stored env check.
    let stored: Vec<Record> = {
        let s = store.lock().expect("lock");
        s.events_since(row.id, 0)
            .expect("events")
            .iter()
            .map(|e| Record::from_row(&e.kind, &e.payload_json).expect("parse"))
            .collect()
    };
    let env = stored
        .iter()
        .find_map(|r| match r {
            Record::Agent(skyelab_agent::Event::Unknown(v)) if v["method"] == "fake/env" => {
                Some(v["params"].clone())
            }
            _ => None,
        })
        .expect("fake/env stored");
    assert_eq!(env["gemini_home"], gemini_home.to_str().expect("utf-8"));

    // Handoff availability: an Antigravity thread offers ContinueInClaude, not ContinueInAntigravity.
    thread.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    let (claude_ok, agy_ok) = cx.update(|window, cx| {
        (
            window.is_action_available(&ContinueInClaude, cx),
            window.is_action_available(&ContinueInAntigravity, cx),
        )
    });
    assert!(claude_ok && !agy_ok);

    // Rebind project to Claude and hand off.
    let mut rebound = AccountsConfig::load(&accounts_path).expect("load");
    rebound.bindings.clear();
    rebound
        .add_binding(Binding::new(project.clone(), "acme".into()))
        .expect("rebind");
    rebound.save(&accounts_path).expect("save");
    cx.update(|_, cx| cx.set_global(AccountsFile(accounts_path.clone())));
    ws.update(cx, |ws, cx| {
        ws.config = rebound;
        ws.push_config(cx);
    });
    cx.run_until_parked();
    cx.dispatch_action(HandOffThread {
        id: row.id,
        to: Provider::Claude,
    });
    wait_until(cx, "handoff created", |cx| {
        ws.read_with(cx, |ws, _| {
            ws.threads
                .iter()
                .any(|t| t.forked_from == Some(row.id) && t.account_id == "acme")
        })
    });
}

/// The prompts the fake got, as the `session/prompt` requests it echoed back.
fn prompts(store: &SharedStore, id: i64) -> usize {
    let s = store.lock().expect("lock");
    s.events_since(id, 0)
        .expect("events")
        .iter()
        .filter_map(|e| Record::from_row(&e.kind, &e.payload_json).ok())
        .filter(|r| {
            matches!(r, Record::Agent(skyelab_agent::Event::Unknown(v))
                if v["method"] == "fake/request" && v["params"]["method"] == "session/prompt")
        })
        .count()
}

fn queued(thread: &Entity<ThreadView>, cx: &mut VisualTestContext) -> Vec<String> {
    thread.read_with(cx, |t, _| {
        t.composer.queue.iter().map(|q| q.text.clone()).collect()
    })
}

#[gpui::test]
fn a_follow_up_waits_in_the_composer_queue_and_a_stop_pauses_it(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    cx.update(|cx| {
        crate::settings::init(cx);
        skyelab_terminal::init(cx);
        init(cx);
        cx.set_global(AntigravityBin(fake_antigravity()));
    });
    let home = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(home.path()).expect("canonicalize");
    let project = root.join("demo");
    std::fs::create_dir_all(&project).expect("project dir");
    let gemini_home = root.join(".antigravity-work");
    std::fs::create_dir_all(&gemini_home).expect("gemini_home");
    std::fs::write(gemini_home.join("fake-login"), "me@example.com\n").expect("login");
    let accounts_path = root.join("accounts.toml");
    let mut config = AccountsConfig::default();
    config
        .add_account(Account {
            id: "agy".into(),
            label: "Antigravity".into(),
            provider: Provider::Antigravity,
            config_dir: gemini_home,
            gh_config_dir: None,
            ssh_agent: false,
        })
        .expect("add agy");
    config
        .add_binding(Binding::new(project.clone(), "agy".into()))
        .expect("bind");
    config.save(&accounts_path).expect("save");
    let store: SharedStore = Arc::new(Mutex::new(Store::open_in_memory().expect("store")));
    let backend = Backend {
        store: store.clone(),
        claude_bin: root.join("no-such-claude"),
    };
    let (ws, cx) = cx.add_window_view(|window, cx| {
        let ws = Workspace::new(
            root.clone(),
            Some(accounts_path),
            config,
            None,
            backend,
            window,
            cx,
        );
        window.focus(&ws.focus, cx);
        ws
    });
    ws.update(cx, |ws, cx| ws.add_project(project.clone(), cx));
    wait_until(cx, "project stored", |cx| {
        ws.read_with(cx, |ws, _| !ws.projects.is_empty())
    });
    let id = ws.read_with(cx, |ws, _| ws.projects[0].id);
    cx.dispatch_action(SelectProject { id });
    cx.run_until_parked();
    cx.dispatch_action(NewThread);
    cx.run_until_parked();
    let thread: Entity<ThreadView> = ws
        .read_with(cx, |ws, _| ws.open_threads.last().cloned())
        .expect("thread tab");
    let send = |text: &str, cx: &mut VisualTestContext| {
        thread.update_in(cx, |t, window, cx| {
            t.prompt.update(cx, |p, cx| p.set_value(text, window, cx));
            t.focus_prompt(window, cx);
        });
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
    };

    // "hang" holds the turn until it is cancelled.
    send("hang", cx);
    wait_until(cx, "the turn to run", |cx| {
        let row = thread.read_with(cx, |t, _| t.thread.as_ref().map(|t| t.id));
        thread.read_with(cx, |t, _| t.turn_running()) && row.is_some_and(|id| prompts(&store, id) == 1)
    });
    let row = thread.read_with(cx, |t, _| t.thread.as_ref().expect("row").id);
    // Enter steers by default; Antigravity can't, so the message waits here.
    send("two", cx);
    assert_eq!(queued(&thread, cx), ["two"], "queued in the composer");
    // Send now can't push it into the turn either: it stays queued, and says why.
    thread.update_in(cx, |t, window, cx| {
        let id = t.composer.queue.first().expect("two");
        t.send_queued_now(id, window, cx);
    });
    assert_eq!(queued(&thread, cx), ["two"]);
    let notice = thread.read_with(cx, |t, _| t.composer.notice.clone());
    assert!(
        notice.is_some_and(|n| n.contains("Antigravity can't steer")),
        "notice"
    );
    thread.update_in(cx, |t, window, cx| {
        t.interrupt(&super::thread::Interrupt, window, cx)
    });
    wait_until(cx, "the stopped turn to end", |cx| {
        thread.read_with(cx, |t, _| !t.turn_running())
    });
    cx.run_until_parked();
    thread.read_with(cx, |t, _| assert!(t.composer.queue.paused, "the stop paused it"));
    assert_eq!(queued(&thread, cx), ["two"]);
    assert_eq!(prompts(&store, row), 1, "nothing went after the stop");
}
