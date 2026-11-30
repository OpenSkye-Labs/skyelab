//! The analytics allowlist: every event the app can emit carries only listed names, listed keys and fixed values,
//! and its batch body never holds a path, an address or free text.

use super::analytics::*;

fn every_string(v: &serde_json::Value, out: &mut Vec<String>) {
    match v {
        serde_json::Value::String(s) => out.push(s.clone()),
        serde_json::Value::Array(a) => a.iter().for_each(|v| every_string(v, out)),
        serde_json::Value::Object(o) => o.iter().for_each(|(k, v)| {
            out.push(k.clone());
            every_string(v, out);
        }),
        _ => {}
    }
}

#[test]
fn every_event_uses_only_listed_names_keys_and_values() {
    let all = Event::every();
    // Exhaustive on purpose: a new variant doesn't compile until it has an index here and a sample in `every`.
    let index = |e: &Event| match e {
        Event::AppLaunched { .. } => 0,
        Event::AccountAdded { .. } => 1,
        Event::FolderBound => 2,
        Event::ThreadStarted { .. } => 3,
        Event::TurnCompleted(_) => 4,
        Event::TurnFailed { .. } => 5,
        Event::PermissionAsked { .. } => 6,
        Event::PermissionAnswered { .. } => 7,
        Event::PageOpened(_) => 8,
        Event::Git { .. } => 9,
        Event::Generated { .. } => 10,
        Event::Crash(_) => 11,
    };
    let mut seen: Vec<usize> = all.iter().map(index).collect();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(
        seen,
        (0..12).collect::<Vec<_>>(),
        "every variant is sampled"
    );
    let names: std::collections::BTreeSet<_> = all.iter().map(Event::name).collect();
    assert_eq!(
        names.len(),
        EVENTS.len(),
        "every listed name is emitted by a sample"
    );
    for e in &all {
        assert!(EVENTS.contains(&e.name()), "{} is not listed", e.name());
        for (key, value) in e.props() {
            assert!(KEYS.contains(&key), "{key} on {} is not listed", e.name());
            match value {
                Value::Bool(_) | Value::Num(_) => {}
                Value::Str(s) => assert!(
                    allowed_values(key).contains(&s),
                    "{key}={s} on {} is not a fixed value",
                    e.name()
                ),
                Value::Code(c) => assert!(
                    c.as_str().chars().all(|ch| ch.is_ascii_lowercase()
                        || ch.is_ascii_digit()
                        || "_:-".contains(ch)),
                    "{key}={} on {}",
                    c.as_str(),
                    e.name()
                ),
            }
        }
    }
}

#[test]
fn batch_body_is_posthog_batch_with_anonymous_events() {
    let id = "0b0f8f3e-3c55-4c3a-9a43-1c1b6b1d2f10";
    let stamped: Vec<Stamped> = Event::every().into_iter().map(Stamped::now).collect();
    let body = batch_body("phc_test", id, &stamped);
    let json: serde_json::Value = serde_json::from_slice(&body).expect("json");
    assert_eq!(json["api_key"], "phc_test");
    let batch = json["batch"].as_array().expect("batch");
    assert_eq!(batch.len(), Event::every().len());
    for e in batch {
        let props = &e["properties"];
        assert_eq!(props["distinct_id"], id);
        assert_eq!(props["$process_person_profile"], false);
        assert_eq!(props["$geoip_disable"], true);
        assert!(e["event"].is_string() && e["timestamp"].is_string());
    }
    for e in batch {
        for key in e["properties"].as_object().expect("props").keys() {
            assert!(KEYS.contains(&key.as_str()), "{key} is sent but not listed");
        }
    }
    let mut strings = Vec::new();
    every_string(&json["batch"], &mut strings);
    for s in strings {
        assert!(
            !s.contains('/') && !s.contains('\\') && !s.contains('@'),
            "{s} looks like a path or an address"
        );
    }
}

#[test]
fn mappers_fold_free_text_into_fixed_values() {
    assert_eq!(model_family("claude-opus-5-5"), "opus");
    assert_eq!(model_family("claude-sonnet-5-5[1m]"), "sonnet");
    assert_eq!(model_family("gpt-5.3-codex"), "gpt");
    assert_eq!(model_family("/Users/someone/model"), "other");
    assert_eq!(tool_kind("Bash"), "bash");
    assert_eq!(tool_kind("MultiEdit"), "edit");
    assert_eq!(tool_kind("mcp__github__create_issue"), "mcp");
    assert_eq!(tool_kind("/etc/passwd"), "other");
    assert_eq!(git_failure("remote: Permission denied (403)"), "auth");
    assert_eq!(
        git_failure("! [rejected] main -> main (non-fast-forward)"),
        "rejected"
    );
    assert_eq!(git_failure("something odd at /home/x"), "other");
    assert_eq!(
        git_failure("no upstream for 4033ab1 (line 14012)"),
        "other",
        "digits inside other words"
    );
    assert_eq!(git_failure("the webhook said no"), "other");
    assert_eq!(
        git_failure("husky - pre-commit hook exited with code 1"),
        "hook"
    );
    assert!(Code::new("workspace::composer").is_some());
    assert!(Code::new("a/b").is_none());
    assert!(Code::new("someone@example").is_none());
    assert!(Code::new("").is_none());
    assert!(Code::new(&"x".repeat(65)).is_none());
}

#[test]
fn a_stray_literal_reads_as_other() {
    let e = Event::ThreadStarted {
        provider: crate::Provider::Claude,
        mode: "/Users/someone",
    };
    assert!(e.props().contains(&("mode", Value::Str("other"))));
}

#[test]
fn account_changes_count_new_accounts_and_newly_bound_folders() {
    let before: crate::AccountsConfig = toml::from_str(
        r#"
[[account]]
id = "work"
label = "Work"
config_dir = "/tmp/w"
"#,
    )
    .expect("config");
    let mut after = before.clone();
    after
        .add_account(crate::Account {
            id: "side".into(),
            label: "Side".into(),
            provider: crate::Provider::Codex,
            config_dir: "/tmp/s".into(),
            ..before.accounts[0].clone()
        })
        .expect("add");
    crate::onboarding::bind_project(&mut after, std::path::Path::new("/tmp"), "work")
        .expect("bind");
    assert_eq!(
        account_changes(&before, &after),
        [
            Event::AccountAdded {
                provider: crate::Provider::Codex
            },
            Event::FolderBound
        ]
    );
    assert!(
        account_changes(&after, &after).is_empty(),
        "a rebind or a save with no change adds nothing"
    );
}
