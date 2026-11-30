//! Acceptance (criterion 7): an import keeps what T3 had (titles, times, messages in order with each turn closed,
//! the attachments note, sessions, history-only labels, archived state, scripts), and a second import adds nothing.

use super::import_t3::job::{Outcome, write};
use super::import_t3_rig::{SESSION, fx, t3};
use super::thread_model::Record;
use super::threads_test::stored_records;
use skyelab_agent::import::t3 as reader;
use skyelab_agent::{Block, Event};
use skyelab_core::{Account, AccountsConfig, Binding, Provider};
use skyelab_store::Store;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

fn counts(store: &super::SharedStore) -> (usize, usize, usize, usize) {
    let s = store.lock().expect("lock");
    let projects = s.list_projects().expect("projects");
    let threads: Vec<_> = projects
        .iter()
        .flat_map(|p| s.list_threads(p.id).expect("threads"))
        .collect();
    let events: usize = threads
        .iter()
        .map(|t| s.events_since(t.id, 0).expect("events").len())
        .sum();
    let scripts: usize = projects
        .iter()
        .map(|p| s.project_scripts(p.id).expect("scripts").len())
        .sum();
    (projects.len(), threads.len(), events, scripts)
}

#[test]
fn the_store_keeps_what_t3_had_once() {
    let acme_tmp = tempfile::tempdir().expect("tempdir");
    let acme = acme_tmp.path().canonicalize().expect("real");
    let t = t3(&acme);
    let alpha = t.folder("code/alpha");
    fx::project(
        &t.db,
        "p-a",
        "alpha",
        &alpha,
        r#"[{"id":"s1","name":"Test","command":"cargo test","icon":"test","runOnWorktreeCreate":false},
            {"id":"s2","name":"Setup","command":"make deps","icon":"configure","runOnWorktreeCreate":true}]"#,
    );
    fx::thread(&t.db, "t-res", "p-a", "Fix login", ("claude-acme", "claudeAgent"), Some(SESSION), false);
    fx::thread(&t.db, "t-ro", "p-a", "Elsewhere", ("claude-other", "claudeAgent"), Some("0b9d6f9e-2222-4c4c-8a8a-000000000002"), false);
    fx::thread(&t.db, "t-arch", "p-a", "Old idea", ("claude-acme", "claudeAgent"), None, true);
    fx::message(&t.db, "m1", "t-res", "user", "hello", "2026-11-03T09:00:01.000Z");
    fx::message(&t.db, "m2", "t-res", "assistant", "hi there", "2026-11-03T09:00:02.000Z");
    let with_files = serde_json::json!({ "text": "again", "attachments": [{ "type": "image", "id": "a" }, { "type": "file", "id": "b" }] });
    t.db.execute(
        "INSERT INTO orchestration_v2_projection_messages (message_id, thread_id, role, created_at, updated_at,
           payload_json) VALUES ('m3', 't-res', 'user', '2026-11-03T09:00:03.000Z', 'x', ?1)",
        [with_files.to_string()],
    )
    .expect("message with attachments");
    fx::message(&t.db, "m4", "t-res", "assistant", "done", "2026-11-03T09:00:04.000Z");
    fx::claude_session(&acme, &alpha, SESSION);
    let mut config = AccountsConfig {
        accounts: vec![Account {
            id: "acme".into(),
            label: "Work".into(),
            provider: Provider::Claude,
            config_dir: acme.clone(),
            gh_config_dir: None,
            ssh_agent: false,
        }],
        bindings: Vec::new(),
    };
    config
        .add_binding(Binding::new(alpha.clone(), "acme".into()))
        .expect("bind");
    let snap = reader::read(&t.paths.state, &t.paths.scratch).expect("read");
    let store: super::SharedStore = Arc::new(Mutex::new(Store::open_in_memory().expect("store")));
    let accepted = [super::import_t3::job::Choice {
        project: "p-a".into(),
        dir: alpha.clone(),
        account: "acme".into(),
        locked: true,
    }];
    let run = || {
        write(&store, &snap, &config, &t.home, &accepted, &AtomicBool::new(false), &|_, _| {})
            .expect("writes")
    };

    assert_eq!(
        run(),
        Outcome {
            projects: 1,
            resumable: 1,
            read_only: 2,
            already: 0,
            cancelled: false
        }
    );
    let after_first = counts(&store);
    let (project, threads) = {
        let s = store.lock().expect("lock");
        let p = s.list_projects().expect("projects").remove(0);
        let ts = s.list_threads(p.id).expect("threads");
        (p, ts)
    };
    assert_eq!((project.name.as_str(), project.path.as_path()), ("alpha", alpha.as_path()));
    let scripts = store.lock().expect("lock").project_scripts(project.id).expect("scripts");
    assert_eq!(
        scripts
            .iter()
            .map(|s| (s.name.as_str(), s.command.as_str(), s.setup))
            .collect::<Vec<_>>(),
        vec![("Test", "cargo test", false), ("Setup", "make deps", true)]
    );
    let by = |title: &str| threads.iter().find(|r| r.title == title).expect("thread").clone();

    let res = by("Fix login");
    assert_eq!(res.created_at, 1_793_696_400_000, "T3's own start");
    assert_eq!(res.updated_at, 1_793_782_800_000, "T3's last update");
    assert_eq!((res.agent_session_id.as_deref(), res.history_only.as_deref()), (Some(SESSION), None));
    assert_eq!(res.account_id, "acme");
    let text = |s: &str| Record::Agent(Event::Assistant { content: vec![Block::Text { text: s.into() }] });
    let records = stored_records(&store, res.id);
    assert_eq!(records.len(), 6, "{records:?}");
    assert_eq!(records[0], Record::Prompt("hello".into()));
    assert_eq!(records[1], text("hi there"));
    assert!(matches!(records[2], Record::Agent(Event::Result { .. })));
    assert_eq!(records[3], Record::Prompt("again\n\n(2 attachments not imported)".into()));
    assert_eq!(records[4], text("done"));
    assert!(matches!(records[5], Record::Agent(Event::Result { .. })));

    let ro = by("Elsewhere");
    assert_eq!(ro.agent_session_id, None);
    assert_eq!(ro.history_only.as_deref(), Some("T3 instance claude-other"));
    assert_ne!(ro.account_id, "acme", "never the folder's account");
    let old = by("Old idea");
    assert!(old.archived_at.is_some());
    assert!(old.history_only.is_some(), "no session to continue");

    assert_eq!(
        run(),
        Outcome {
            projects: 1,
            resumable: 0,
            read_only: 0,
            already: 3,
            cancelled: false
        }
    );
    assert_eq!(counts(&store), after_first, "a second import adds nothing");
}
