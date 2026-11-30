//! Reading T3 Code's state: read only (WAL included, nothing written), bad rows skipped and counted, unknown shapes and
//! a busy or migrating T3 refused, legacy v1 threads included. Synthetic data only.

#[path = "common/t3_fixture.rs"]
mod t3_fixture;

use skyelab_agent::import::t3;
use std::path::{Path, PathBuf};
use t3_fixture as fx;

/// Reads `state` with a private scratch dir, and checks no copy is left in it afterwards.
fn read(state: &Path) -> anyhow::Result<t3::Snapshot> {
    let scratch = tempfile::tempdir().expect("scratch");
    let out = t3::read(state, scratch.path());
    let left: Vec<_> = std::fs::read_dir(scratch.path())
        .expect("scratch")
        .collect();
    assert!(left.is_empty(), "the temp copy is deleted: {left:?}");
    out
}

fn bytes(p: &Path) -> Vec<u8> {
    std::fs::read(p).expect("read file")
}

#[test]
fn state_dir_follows_t3s_own_rule() {
    let home = Path::new("/home/someone");
    assert_eq!(
        t3::state_dir(home, None),
        PathBuf::from("/home/someone/.t3/userdata")
    );
    assert_eq!(
        t3::state_dir(home, Some(Path::new("/data/t3"))),
        PathBuf::from("/data/t3/userdata")
    );
}

#[test]
fn reads_a_live_wal_database_without_writing_it() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let home = tmp.path();
    let state = fx::state_dir(home);
    let alpha = home.join("code/alpha");
    std::fs::create_dir_all(&alpha).expect("alpha");
    fx::settings(
        &state,
        &serde_json::json!({ "providerInstances": {
            "claude-work": { "driver": "claudeAgent", "config": { "homePath": home.join("acct-a") } },
            "codex-main": { "driver": "codex", "config": { "homePath": home.join("acct-c") } },
        }})
        .to_string(),
    );
    // Held open with autocheckpoint off: these rows live only in the -wal file, as while T3 runs.
    let db = fx::open(&state);
    fx::project(
        &db,
        "p-alpha",
        "alpha",
        &alpha,
        r#"[{"id":"s1","name":"Test","command":"cargo test","icon":"test","runOnWorktreeCreate":false},
            {"id":"s2","name":"Setup","command":"make deps","icon":"configure","runOnWorktreeCreate":true}]"#,
    );
    fx::thread(
        &db,
        "t-1",
        "p-alpha",
        "Fix login",
        ("claude-work", "claudeAgent"),
        Some("0b9d6f9e-1111-4c4c-8a8a-000000000001"),
        false,
    );
    fx::thread(
        &db,
        "t-2",
        "p-alpha",
        "Old idea",
        ("codex-main", "codex"),
        Some("thr-2"),
        true,
    );
    fx::message(
        &db,
        "m1",
        "t-1",
        "user",
        "hello",
        "2026-11-03T09:00:01.000Z",
    );
    fx::message(
        &db,
        "m2",
        "t-1",
        "assistant",
        "hi there",
        "2026-11-03T09:00:02.000Z",
    );
    fx::message(
        &db,
        "m3",
        "t-1",
        "system",
        "ignored",
        "2026-11-03T09:00:03.000Z",
    );
    db.execute(
        "INSERT INTO projection_projects (project_id, title, workspace_root, scripts_json, created_at, updated_at,
           deleted_at) VALUES ('p-gone', 'gone', '/nowhere', '[]', 'x', 'x', '2026-11-01T00:00:00.000Z')",
        [],
    )
    .expect("deleted project");
    let wal = state.join("statev2.sqlite-wal");
    assert!(
        std::fs::metadata(&wal).expect("wal").len() > 0,
        "rows are in the WAL"
    );
    let before = (
        bytes(&state.join("statev2.sqlite")),
        bytes(&wal),
        bytes(&state.join("settings.json")),
    );

    let snap = read(&state).expect("read");

    let after = (
        bytes(&state.join("statev2.sqlite")),
        bytes(&wal),
        bytes(&state.join("settings.json")),
    );
    assert!(before == after, "T3's files are untouched");
    drop(db);

    assert_eq!(snap.skipped_rows, 0);
    assert_eq!(snap.projects.len(), 1, "the deleted project is left out");
    let p = &snap.projects[0];
    assert_eq!((p.id.as_str(), p.title.as_str()), ("p-alpha", "alpha"));
    assert_eq!(p.root, alpha);
    assert_eq!(
        p.scripts
            .iter()
            .map(|s| (s.name.as_str(), s.command.as_str(), s.setup))
            .collect::<Vec<_>>(),
        vec![("Test", "cargo test", false), ("Setup", "make deps", true)]
    );
    let t1 = p.threads.iter().find(|t| t.id == "t-1").expect("t-1");
    assert_eq!(t1.title, "Fix login");
    assert_eq!(t1.instance.as_deref(), Some("claude-work"));
    assert_eq!(
        t1.native_id.as_deref(),
        Some("0b9d6f9e-1111-4c4c-8a8a-000000000001")
    );
    assert!(!t1.archived && !t1.legacy);
    assert_eq!(t1.created_ms, 1_793_696_400_000, "2026-11-03T09:00:00Z");
    assert_eq!(
        t1.messages
            .iter()
            .map(|m| (m.user, m.text.as_str()))
            .collect::<Vec<_>>(),
        vec![(true, "hello"), (false, "hi there")],
        "user and assistant messages, in order; system ones left out"
    );
    let t2 = p.threads.iter().find(|t| t.id == "t-2").expect("t-2");
    assert!(t2.archived);
    let codex = snap
        .instances
        .iter()
        .find(|i| i.id == "codex-main")
        .expect("codex instance");
    assert_eq!(codex.provider, Some(skyelab_core::Provider::Codex));
    assert_eq!(codex.home.as_deref(), Some(home.join("acct-c").as_path()));
}

/// Every file in `dir` with its bytes, sorted: the state dir's whole visible state.
fn listing(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out: Vec<_> = std::fs::read_dir(dir)
        .expect("list dir")
        .map(|e| e.expect("entry"))
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| {
            (
                e.file_name().to_string_lossy().into_owned(),
                bytes(&e.path()),
            )
        })
        .collect();
    out.sort();
    out
}

#[test]
fn reads_a_quit_t3_without_leaving_files_behind() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let state = fx::state_dir(tmp.path());
    {
        let db = fx::open(&state);
        fx::project(&db, "p-alpha", "alpha", Path::new("/w/alpha"), "[]");
        fx::thread(
            &db,
            "t-1",
            "p-alpha",
            "One",
            ("claudeAgent", "claudeAgent"),
            None,
            false,
        );
        fx::message(
            &db,
            "m1",
            "t-1",
            "user",
            "hello",
            "2026-11-03T09:00:01.000Z",
        );
    } // closed: SQLite checkpoints and removes -wal and -shm, as when T3 quits
    assert!(!state.join("statev2.sqlite-wal").exists());
    let before = listing(&state);

    let snap = read(&state).expect("read");

    assert_eq!(snap.projects[0].threads[0].messages.len(), 1);
    assert_eq!(
        listing(&state),
        before,
        "no -wal or -shm left in T3's folder"
    );
}

#[test]
fn bad_rows_are_skipped_and_counted() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let state = fx::state_dir(tmp.path());
    let db = fx::open(&state);
    fx::project(&db, "p-good", "alpha", Path::new("/w/alpha"), "[]");
    fx::project(&db, "p-bad", "beta", Path::new("/w/beta"), "not json");
    fx::thread(
        &db,
        "t-1",
        "p-good",
        "One",
        ("claudeAgent", "claudeAgent"),
        None,
        false,
    );
    fx::message(&db, "m1", "t-1", "user", "fine", "2026-11-03T09:00:01.000Z");
    db.execute(
        "INSERT INTO orchestration_v2_projection_messages (message_id, thread_id, role, created_at, updated_at,
           payload_json) VALUES ('m2', 't-1', 'assistant', 'x', 'x', '{broken')",
        [],
    )
    .expect("bad message");

    let snap = read(&state).expect("read");
    assert_eq!(snap.skipped_rows, 2);
    assert_eq!(snap.projects.len(), 1);
    assert_eq!(snap.projects[0].threads[0].messages.len(), 1);
}

#[test]
fn an_unknown_schema_is_refused() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let state = fx::state_dir(tmp.path());
    fx::open(&state)
        .execute_batch("DROP TABLE orchestration_v2_projection_threads")
        .expect("drop");
    let err = read(&state).expect_err("refused").to_string();
    assert!(err.contains("isn't supported"), "{err}");
}

#[test]
fn a_migrating_t3_is_refused() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let state = fx::state_dir(tmp.path());
    std::fs::create_dir(state.join(".v2-import-123-abc")).expect("copy dir");
    let err = read(&state).expect_err("refused").to_string();
    assert!(err.contains("migrating"), "{err}");

    let tmp = tempfile::tempdir().expect("tempdir");
    let state = fx::state_dir(tmp.path());
    fx::open(&state)
        .execute(
            "INSERT INTO effect_sql_migrations VALUES (53, 'OrchestrationV2')",
            [],
        )
        .expect("preview id");
    let err = read(&state).expect_err("refused").to_string();
    assert!(err.contains("migrating"), "{err}");
}

#[test]
fn a_locked_database_is_refused_in_time() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let state = tmp.path().join(".t3/userdata");
    std::fs::create_dir_all(&state).expect("state");
    // A rollback-journal DB under an exclusive write lock: readers can't get in.
    let db = rusqlite::Connection::open(state.join("statev2.sqlite")).expect("db");
    db.execute_batch(fx::SCHEMA).expect("schema");
    db.execute_batch("BEGIN EXCLUSIVE; INSERT INTO effect_sql_migrations VALUES (121, 'x');")
        .expect("lock");
    let start = std::time::Instant::now();
    let err = read(&state).expect_err("refused").to_string();
    assert!(err.contains("busy"), "{err}");
    assert!(start.elapsed() < std::time::Duration::from_secs(5));
}

#[test]
fn legacy_v1_threads_come_with_their_messages() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let state = fx::state_dir(tmp.path());
    let db = fx::open(&state);
    fx::project(&db, "p-alpha", "alpha", Path::new("/w/alpha"), "[]");
    fx::legacy_thread(
        &db,
        "t-old",
        "p-alpha",
        "Before v2",
        &[("user", "old question"), ("assistant", "old answer")],
    );

    let snap = read(&state).expect("read");
    let t = &snap.projects[0].threads[0];
    assert_eq!(t.title, "Before v2");
    assert!(t.legacy);
    assert_eq!(
        (t.instance.as_deref(), t.native_id.as_deref()),
        (None, None)
    );
    assert_eq!(
        t.messages
            .iter()
            .map(|m| (m.user, m.text.as_str()))
            .collect::<Vec<_>>(),
        vec![(true, "old question"), (false, "old answer")]
    );
}
