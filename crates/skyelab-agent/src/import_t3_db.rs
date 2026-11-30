//! T3's tables, read inside one read transaction: probed first, decoded row by row, bad rows counted.

use super::legacy::read_legacy;
use super::{
    BUSY, MAX_MESSAGES, MAX_TEXT, MAX_THREADS, MAX_TITLE, Message, Project, Script, Snapshot,
    Thread,
};
use anyhow::{Result, bail};
use rusqlite::{Connection, OptionalExtension as _};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

pub(super) fn unsupported(what: &str) -> anyhow::Error {
    anyhow::anyhow!("This T3 Code version isn't supported (no {what}).")
}

pub(super) fn busy_or(e: rusqlite::Error, what: &'static str) -> anyhow::Error {
    if e.sqlite_error_code() == Some(rusqlite::ErrorCode::DatabaseBusy)
        || e.sqlite_error_code() == Some(rusqlite::ErrorCode::DatabaseLocked)
    {
        anyhow::anyhow!("T3 Code is busy writing its data. Try again in a moment.")
    } else {
        anyhow::Error::new(e).context(what)
    }
}

/// A table's columns; empty when it doesn't exist.
pub(super) fn columns(conn: &Connection, table: &str) -> Result<HashSet<String>> {
    let mut stmt = conn
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(|e| busy_or(e, "reading T3 Code's tables"))?;
    let names = stmt
        .query_map([], |r| r.get::<_, String>(1))
        .map_err(|e| busy_or(e, "reading T3 Code's tables"))?;
    Ok(names.filter_map(Result::ok).collect())
}

pub(super) fn require(cols: &HashSet<String>, table: &str, needed: &[&str]) -> Result<()> {
    if cols.is_empty() {
        return Err(unsupported(table));
    }
    match needed.iter().find(|c| !cols.contains(**c)) {
        Some(c) => Err(unsupported(&format!("{table}.{c}"))),
        None => Ok(()),
    }
}

/// `col` when the table has it, else `NULL`: optional columns come and go between T3 versions.
pub(super) fn opt(cols: &HashSet<String>, col: &str) -> String {
    if cols.contains(col) {
        col.to_owned()
    } else {
        format!("NULL AS {col}")
    }
}

pub(super) fn ms(t: Option<&str>) -> i64 {
    t.and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
        .map_or(0, |t| t.timestamp_millis())
}

pub(super) fn cut(mut s: String, max: usize) -> String {
    if s.len() > max {
        let mut end = max;
        while !s.is_char_boundary(end) {
            end -= 1;
        }
        s.truncate(end);
    }
    s
}

pub(super) fn title(s: String) -> String {
    s.chars().take(MAX_TITLE).collect()
}

pub(super) fn read_conn(conn: &Connection) -> Result<Snapshot> {
    conn.busy_timeout(BUSY)?;
    // One read transaction: every table as of the same moment.
    conn.execute_batch("BEGIN")
        .map_err(|e| busy_or(e, "reading T3 Code's data"))?;
    let out = read_tables(conn);
    let _ = conn.execute_batch("COMMIT");
    out
}

fn read_tables(conn: &Connection) -> Result<Snapshot> {
    let migrations = columns(conn, "effect_sql_migrations")?;
    require(
        &migrations,
        "effect_sql_migrations",
        &["migration_id", "name"],
    )?;
    // T3 renumbers its preview migrations 53/54 on start; until it has, its own reads would wait too.
    let preview: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM effect_sql_migrations WHERE name = 'OrchestrationV2' AND migration_id IN (53, 54)",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| busy_or(e, "reading T3 Code's migrations"))?;
    if preview.is_some() {
        bail!("T3 Code is migrating its data. Try again once T3 Code has finished starting.");
    }

    let mut snap = Snapshot::default();
    let pcols = columns(conn, "projection_projects")?;
    require(
        &pcols,
        "projection_projects",
        &["project_id", "title", "workspace_root", "scripts_json"],
    )?;
    let tcols = columns(conn, "orchestration_v2_projection_threads")?;
    require(
        &tcols,
        "orchestration_v2_projection_threads",
        &[
            "thread_id",
            "project_id",
            "title",
            "created_at",
            "updated_at",
        ],
    )?;
    let mcols = columns(conn, "orchestration_v2_projection_messages")?;
    require(
        &mcols,
        "orchestration_v2_projection_messages",
        &["thread_id", "role", "created_at", "payload_json"],
    )?;

    let mut projects = read_projects(conn, &pcols, &mut snap.skipped_rows)?;
    let natives = read_natives(conn)?;
    let mut threads = read_threads(conn, &tcols, &natives, &mut snap.skipped_rows)?;
    let mut messages = read_messages(conn, &mcols, &mut snap.skipped_rows)?;
    read_legacy(conn, &mut threads, &mut messages, &mut snap.skipped_rows)?;

    for (pid, mut t) in threads {
        let Some(p) = projects.iter_mut().find(|p| p.id == pid) else {
            continue; // its project was deleted or didn't decode
        };
        t.messages = messages.remove(&t.id).unwrap_or_default();
        if t.cwd.as_os_str().is_empty() {
            t.cwd = p.root.clone();
        }
        p.threads.push(t);
    }
    for p in &mut projects {
        p.threads.sort_by_key(|t| t.created_ms);
    }
    snap.projects = projects;
    Ok(snap)
}

fn read_projects(
    conn: &Connection,
    cols: &HashSet<String>,
    skipped: &mut usize,
) -> Result<Vec<Project>> {
    let sql = format!(
        "SELECT project_id, title, workspace_root, scripts_json, {}, {} FROM projection_projects ORDER BY rowid",
        opt(cols, "archived_at"),
        opt(cols, "deleted_at")
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| busy_or(e, "reading T3 Code's projects"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, Option<String>>(5)?,
            ))
        })
        .map_err(|e| busy_or(e, "reading T3 Code's projects"))?;
    let mut out = Vec::new();
    for row in rows {
        let Ok((id, name, root, scripts, archived, deleted)) = row else {
            *skipped += 1;
            continue;
        };
        if deleted.is_some() {
            continue;
        }
        let Ok(Value::Array(list)) = serde_json::from_str::<Value>(&scripts) else {
            *skipped += 1;
            continue;
        };
        let scripts = list
            .iter()
            .filter_map(|s| {
                Some(Script {
                    name: title(s["name"].as_str()?.to_owned()),
                    command: cut(s["command"].as_str()?.to_owned(), MAX_TEXT),
                    setup: s["runOnWorktreeCreate"].as_bool().unwrap_or(false),
                })
            })
            .collect();
        out.push(Project {
            id,
            title: title(name),
            root: PathBuf::from(root),
            archived: archived.is_some(),
            scripts,
            threads: Vec::new(),
        });
    }
    Ok(out)
}

/// Provider thread id → the agent's own id (`payload_json.nativeThreadRef.nativeId`).
fn read_natives(conn: &Connection) -> Result<HashMap<String, String>> {
    let cols = columns(conn, "orchestration_v2_projection_provider_threads")?;
    if !cols.contains("provider_thread_id") || !cols.contains("payload_json") {
        return Ok(HashMap::new()); // nothing to resume with: every thread reads as history
    }
    let mut stmt = conn
        .prepare(&format!(
            "SELECT provider_thread_id, payload_json FROM orchestration_v2_projection_provider_threads LIMIT {MAX_THREADS}"
        ))
        .map_err(|e| busy_or(e, "reading T3 Code's sessions"))?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(|e| busy_or(e, "reading T3 Code's sessions"))?;
    Ok(rows
        .filter_map(Result::ok)
        .filter_map(|(id, payload)| {
            let v: Value = serde_json::from_str(&payload).ok()?;
            Some((id, v["nativeThreadRef"]["nativeId"].as_str()?.to_owned()))
        })
        .collect())
}

/// Thread rows, each with its project's id.
fn read_threads(
    conn: &Connection,
    cols: &HashSet<String>,
    natives: &HashMap<String, String>,
    skipped: &mut usize,
) -> Result<Vec<(String, Thread)>> {
    let sql = format!(
        "SELECT thread_id, project_id, title, created_at, updated_at, {}, {}, {}, {}, {}, {}
         FROM orchestration_v2_projection_threads ORDER BY created_at",
        opt(cols, "archived_at"),
        opt(cols, "deleted_at"),
        opt(cols, "provider_instance_id"),
        opt(cols, "default_provider"),
        opt(cols, "active_provider_thread_id"),
        opt(cols, "payload_json"),
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| busy_or(e, "reading T3 Code's threads"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                [
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ],
                [
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, Option<String>>(5)?,
                    r.get::<_, Option<String>>(6)?,
                    r.get::<_, Option<String>>(7)?,
                    r.get::<_, Option<String>>(8)?,
                    r.get::<_, Option<String>>(9)?,
                    r.get::<_, Option<String>>(10)?,
                ],
            ))
        })
        .map_err(|e| busy_or(e, "reading T3 Code's threads"))?;
    let mut out = Vec::new();
    for row in rows {
        let Ok((
            [id, project, name],
            [
                created,
                updated,
                archived,
                deleted,
                inst,
                default,
                active,
                payload,
            ],
        )) = row
        else {
            *skipped += 1;
            continue;
        };
        if deleted.is_some() {
            continue;
        }
        if out.len() >= MAX_THREADS {
            *skipped += 1;
            continue;
        }
        let payload: Value = payload
            .and_then(|p| serde_json::from_str(&p).ok())
            .unwrap_or(Value::Null);
        let instance = inst
            .or(default)
            .or_else(|| payload["providerInstanceId"].as_str().map(str::to_owned));
        let cwd = payload["worktreePath"]
            .as_str()
            .filter(|w| !w.is_empty())
            .map(PathBuf::from)
            .unwrap_or_default();
        out.push((
            project,
            Thread {
                native_id: active.and_then(|a| natives.get(&a).cloned()),
                id,
                title: title(name),
                created_ms: ms(created.as_deref()),
                updated_ms: ms(updated.as_deref()),
                archived: archived.is_some(),
                instance,
                cwd,
                legacy: false,
                messages: Vec::new(),
            },
        ));
    }
    Ok(out)
}

/// User and assistant messages by thread, oldest first.
fn read_messages(
    conn: &Connection,
    cols: &HashSet<String>,
    skipped: &mut usize,
) -> Result<HashMap<String, Vec<Message>>> {
    let order = if cols.contains("message_id") {
        "created_at, message_id"
    } else {
        "created_at, rowid"
    };
    let mut stmt = conn
        .prepare(&format!(
            "SELECT thread_id, role, created_at, payload_json FROM orchestration_v2_projection_messages
             WHERE role IN ('user', 'assistant') ORDER BY thread_id, {order}"
        ))
        .map_err(|e| busy_or(e, "reading T3 Code's messages"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, String>(3)?,
            ))
        })
        .map_err(|e| busy_or(e, "reading T3 Code's messages"))?;
    let (mut out, mut count) = (HashMap::<String, Vec<Message>>::new(), 0);
    for row in rows {
        let Ok((thread, role, at, payload)) = row else {
            *skipped += 1;
            continue;
        };
        let Ok(v) = serde_json::from_str::<Value>(&payload) else {
            *skipped += 1;
            continue;
        };
        if count >= MAX_MESSAGES {
            *skipped += 1;
            continue;
        }
        count += 1;
        out.entry(thread).or_default().push(Message {
            user: role == "user",
            text: cut(v["text"].as_str().unwrap_or_default().to_owned(), MAX_TEXT),
            at_ms: ms(at.as_deref()),
            attachments: v["attachments"].as_array().map_or(0, Vec::len),
        });
    }
    Ok(out)
}
