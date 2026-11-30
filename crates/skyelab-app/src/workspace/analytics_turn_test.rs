//! Analytics from a real (fake-claude) thread: a finished turn, a permission ask and answer, and a signed-out turn,
//! each logged through the debug build's JSONL sink with nothing but fixed values in it.

use crate::analytics::{self, Sink, Start};
use crate::workspace::claude_folded_turns_test::{one_view, wait_until};
use crate::workspace::thread_model::Item;
use gpui::TestAppContext;
use skyelab_agent::Decision;
use skyelab_core::Provider;
use std::path::Path;

fn events(log: &Path) -> Vec<serde_json::Value> {
    std::fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .map(|l| serde_json::from_str(l).expect("a json line"))
        .collect()
}

fn has(log: &Path, name: &str) -> bool {
    events(log).iter().any(|e| e["event"] == name)
}

fn strings(v: &serde_json::Value, out: &mut Vec<String>) {
    match v {
        serde_json::Value::String(s) => out.push(s.clone()),
        serde_json::Value::Object(o) => o.values().for_each(|v| strings(v, out)),
        serde_json::Value::Array(a) => a.iter().for_each(|v| strings(v, out)),
        _ => {}
    }
}

#[gpui::test]
fn a_thread_logs_its_turns_and_asks_with_clean_values(cx: &mut TestAppContext) {
    let sink = tempfile::tempdir().expect("tempdir");
    let log = sink.path().join("events.jsonl");
    analytics::start(Start {
        consent: Some(true),
        sink: Some(Sink::Log),
        dir: Some(sink.path().join("data")),
        log: Some(log.clone()),
    });
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, Provider::Claude, bin, None);

    one.view
        .update_in(cx, |v, window, cx| v.submit_remote("turn", window, cx))
        .expect("started");
    let turn_with_tokens = |log: &Path| {
        events(log)
            .into_iter()
            .find(|e| e["event"] == "turn_completed" && e["properties"]["tokens_in"] == 1200.0)
    };
    wait_until(cx, "the turn", |_| turn_with_tokens(&log).is_some());

    let before = events(&log).len();
    one.view
        .update_in(cx, |v, window, cx| v.submit_remote("permit", window, cx))
        .expect("sent");
    let ask = |cx: &mut gpui::VisualTestContext| {
        one.view.read_with(cx, |v, _| {
            v.items.iter().find_map(|i| match i {
                Item::Approval(a) if a.decision.is_none() => Some(a.id.clone()),
                _ => None,
            })
        })
    };
    wait_until(cx, "the ask", |cx| ask(cx).is_some());
    let id = ask(cx).expect("asked");
    one.view
        .update(cx, |v, cx| v.answer(&id, Decision::Deny, cx));
    wait_until(cx, "the answer", |_| has(&log, "permission_answered"));
    wait_until(cx, "the turn after the ask", |_| {
        events(&log)[before..]
            .iter()
            .any(|e| e["event"] == "turn_completed")
    });

    one.view
        .update_in(cx, |v, window, cx| v.submit_remote("login", window, cx))
        .expect("sent");
    wait_until(cx, "the signed-out turn", |_| {
        events(&log)
            .iter()
            .any(|e| e["event"] == "turn_failed" && e["properties"]["failure"] == "login")
    });

    let all = events(&log);
    let one_of = |name: &str| {
        all.iter()
            .find(|e| e["event"] == name)
            .unwrap_or_else(|| panic!("no {name}"))["properties"]
            .clone()
    };
    assert_eq!(one_of("thread_started")["provider"], "claude");
    let turn = turn_with_tokens(&log).expect("the turn")["properties"].clone();
    assert_eq!(turn["provider"], "claude");
    assert_eq!(turn["model_family"], "opus");
    assert_eq!(turn["duration_ms"], 900.0);
    assert!(turn["cost_usd"].as_f64() > Some(0.0), "{turn}");
    assert_eq!(turn["tokens_out"], 80.0);
    let firsts: Vec<_> = all
        .iter()
        .filter(|e| e["event"] == "turn_completed")
        .map(|e| e["properties"]["first_in_install"] == true)
        .collect();
    assert_eq!(firsts.iter().filter(|f| **f).count(), 1, "{firsts:?}");
    assert!(firsts[0], "the install's first turn");
    assert_eq!(one_of("permission_asked")["tool"], "bash");
    assert_eq!(one_of("permission_answered")["allowed"], false);

    let home = dirs::home_dir().expect("home").display().to_string();
    let folder = one.dir.display().to_string();
    let mut values = Vec::new();
    all.iter()
        .for_each(|e| strings(&e["properties"], &mut values));
    for v in values {
        assert!(
            !v.contains('/') && !v.contains('\\') && !v.contains('@'),
            "{v}"
        );
        assert!(!v.contains("work"), "the account id: {v}");
        assert!(!v.contains(&folder) && !v.contains(&home), "{v}");
    }
}
