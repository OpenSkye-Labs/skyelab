//! A synthetic T3 Code state dir for the import tests: `statev2.sqlite` in WAL mode with the tables the importer reads
//! (named and shaped as T3 names them), and a `settings.json` with provider instances. Neutral names and temp paths
//! only; never real T3 data.
#![allow(dead_code)] // each test file uses part of it

use rusqlite::{Connection, params};
use std::path::{Path, PathBuf};

pub const SCHEMA: &str = "
CREATE TABLE effect_sql_migrations (migration_id INTEGER PRIMARY KEY, name TEXT NOT NULL);
INSERT INTO effect_sql_migrations VALUES (120, 'PeerLinkReachabilityErrors');
CREATE TABLE projection_projects (
  project_id TEXT PRIMARY KEY, title TEXT NOT NULL, workspace_root TEXT NOT NULL, scripts_json TEXT NOT NULL,
  archived_at TEXT, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT);
CREATE TABLE orchestration_v2_projection_threads (
  thread_id TEXT PRIMARY KEY, project_id TEXT NOT NULL, title TEXT NOT NULL, default_provider TEXT NOT NULL,
  active_provider_thread_id TEXT, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, archived_at TEXT,
  deleted_at TEXT, payload_json TEXT NOT NULL, provider_instance_id TEXT);
CREATE TABLE orchestration_v2_projection_messages (
  message_id TEXT PRIMARY KEY, thread_id TEXT NOT NULL, role TEXT NOT NULL, streaming INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL, payload_json TEXT NOT NULL);
CREATE TABLE orchestration_v2_projection_provider_threads (
  provider_thread_id TEXT PRIMARY KEY, thread_id TEXT, provider TEXT NOT NULL, provider_session_id TEXT,
  status TEXT NOT NULL DEFAULT 'idle', updated_at TEXT NOT NULL, payload_json TEXT NOT NULL,
  driver TEXT, provider_instance_id TEXT);
CREATE TABLE projection_threads (
  thread_id TEXT PRIMARY KEY, project_id TEXT NOT NULL, title TEXT NOT NULL, model TEXT NOT NULL, branch TEXT,
  worktree_path TEXT, latest_turn_id TEXT, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT);
CREATE TABLE projection_thread_messages (
  message_id TEXT PRIMARY KEY, thread_id TEXT NOT NULL, turn_id TEXT, role TEXT NOT NULL, text TEXT NOT NULL,
  is_streaming INTEGER NOT NULL, created_at TEXT NOT NULL, updated_at TEXT NOT NULL);
CREATE TABLE orchestration_v2_legacy_imports (
  thread_id TEXT PRIMARY KEY, source_updated_at TEXT NOT NULL, shell_imported_at TEXT NOT NULL,
  transcript_imported_at TEXT, imported_message_count INTEGER NOT NULL DEFAULT 0, last_error TEXT);
";

/// `<home>/.t3/userdata`, created, with an empty WAL database and the schema.
pub fn state_dir(home: &Path) -> PathBuf {
    let state = home.join(".t3").join("userdata");
    std::fs::create_dir_all(&state).expect("state dir");
    let db = open(&state);
    db.execute_batch(SCHEMA).expect("schema");
    state
}

/// A read-write connection in WAL mode that never checkpoints by itself, so rows stay in the `-wal` file while it is
/// open (as while T3 runs).
pub fn open(state: &Path) -> Connection {
    let db = Connection::open(state.join("statev2.sqlite")).expect("open db");
    db.pragma_update(None, "journal_mode", "wal")
        .expect("wal mode");
    db.pragma_update(None, "wal_autocheckpoint", 0)
        .expect("no autocheckpoint");
    db
}

pub fn settings(state: &Path, json: &str) {
    std::fs::write(state.join("settings.json"), json).expect("settings.json");
}

pub fn project(db: &Connection, id: &str, title: &str, root: &Path, scripts_json: &str) {
    db.execute(
        "INSERT INTO projection_projects (project_id, title, workspace_root, scripts_json, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, '2026-11-01T10:00:00.000Z', '2026-11-02T10:00:00.000Z')",
        params![id, title, root.to_str().expect("utf-8 path"), scripts_json],
    )
    .expect("project row");
}

/// A v2 thread run on `(instance, driver)`, whose provider thread carries `native_id` (Claude's session id, Codex's
/// thread id).
pub fn thread(
    db: &Connection,
    id: &str,
    project: &str,
    title: &str,
    (instance, driver): (&str, &str),
    native_id: Option<&str>,
    archived: bool,
) {
    let provider_thread = format!("pt-{id}");
    let payload = serde_json::json!({ "id": id, "projectId": project, "title": title, "providerInstanceId": instance });
    db.execute(
        "INSERT INTO orchestration_v2_projection_threads (thread_id, project_id, title, default_provider,
           active_provider_thread_id, created_at, updated_at, archived_at, payload_json, provider_instance_id)
         VALUES (?1, ?2, ?3, ?4, ?5, '2026-11-03T09:00:00.000Z', '2026-11-04T09:00:00.000Z', ?6, ?7, ?4)",
        params![
            id,
            project,
            title,
            instance,
            provider_thread,
            archived.then_some("2026-11-05T09:00:00.000Z"),
            payload.to_string()
        ],
    )
    .expect("thread row");
    let native = serde_json::json!({
        "id": provider_thread, "driver": driver, "providerInstanceId": instance, "appThreadId": id,
        "nativeThreadRef": { "driver": driver, "nativeId": native_id, "strength": "strong" },
    });
    db.execute(
        "INSERT INTO orchestration_v2_projection_provider_threads (provider_thread_id, thread_id, provider,
           updated_at, payload_json, driver, provider_instance_id)
         VALUES (?1, ?2, ?3, '2026-11-04T09:00:00.000Z', ?4, ?5, ?3)",
        params![provider_thread, id, instance, native.to_string(), driver],
    )
    .expect("provider thread row");
}

/// A v2 message; `at` is an ISO-8601 time.
pub fn message(db: &Connection, id: &str, thread: &str, role: &str, text: &str, at: &str) {
    let payload = serde_json::json!({ "id": id, "threadId": thread, "role": role, "text": text, "attachments": [] });
    db.execute(
        "INSERT INTO orchestration_v2_projection_messages (message_id, thread_id, role, created_at, updated_at,
           payload_json) VALUES (?1, ?2, ?3, ?4, ?4, ?5)",
        params![id, thread, role, at, payload.to_string()],
    )
    .expect("message row");
}

/// A v1 thread with no v2 row yet, and its messages.
pub fn legacy_thread(
    db: &Connection,
    id: &str,
    project: &str,
    title: &str,
    messages: &[(&str, &str)],
) {
    db.execute(
        "INSERT INTO projection_threads (thread_id, project_id, title, model, created_at, updated_at)
         VALUES (?1, ?2, ?3, 'm', '2026-10-01T09:00:00.000Z', '2026-10-02T09:00:00.000Z')",
        params![id, project, title],
    )
    .expect("v1 thread row");
    for (n, (role, text)) in messages.iter().enumerate() {
        db.execute(
            "INSERT INTO projection_thread_messages (message_id, thread_id, role, text, is_streaming, created_at,
               updated_at) VALUES (?1, ?2, ?3, ?4, 0, ?5, ?5)",
            params![
                format!("{id}-m{n}"),
                id,
                role,
                text,
                format!("2026-10-01T09:00:0{n}.000Z")
            ],
        )
        .expect("v1 message row");
    }
}

/// A Claude session file for `cwd` in config dir `dir`, as Claude Code lays it out.
pub fn claude_session(dir: &Path, cwd: &Path, id: &str) {
    let folder = dir
        .join("projects")
        // Claude Code keys the folder by its plain path, never Windows' `\\?\` form.
        .join(skyelab_agent::import::claude_dir_name(
            &skyelab_core::files::without_verbatim(cwd),
        ));
    std::fs::create_dir_all(&folder).expect("projects dir");
    std::fs::write(folder.join(format!("{id}.jsonl")), "{}\n").expect("session file");
}

/// A Codex rollout for thread `id` in `CODEX_HOME` `dir`.
pub fn codex_rollout(dir: &Path, id: &str) {
    let folder = dir.join("sessions/2026/11/30");
    std::fs::create_dir_all(&folder).expect("sessions dir");
    std::fs::write(
        folder.join(format!("rollout-2026-11-30T10-00-00-{id}.jsonl")),
        "{}\n",
    )
    .expect("rollout");
}
