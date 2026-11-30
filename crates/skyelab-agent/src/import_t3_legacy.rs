//! T3's older (v1) tables: threads whose transcript T3 hasn't copied into v2 yet.

use super::db::{busy_or, columns, cut, ms, opt, title};
use super::{MAX_MESSAGES, MAX_TEXT, MAX_THREADS, Message, Thread};
use anyhow::Result;
use rusqlite::Connection;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

/// Threads only T3's older (v1) tables hold: missing from v2, or a v2 shell whose transcript T3 hasn't copied yet.
pub(super) fn read_legacy(
    conn: &Connection,
    threads: &mut Vec<(String, Thread)>,
    deleted_in_v2: &HashSet<String>,
    messages: &mut HashMap<String, Vec<Message>>,
    skipped: &mut usize,
) -> Result<()> {
    let tcols = columns(conn, "projection_threads")?;
    let mcols = columns(conn, "projection_thread_messages")?;
    let needed = [
        "thread_id",
        "project_id",
        "title",
        "created_at",
        "updated_at",
    ];
    if needed.iter().any(|c| !tcols.contains(*c))
        || ["thread_id", "role", "text", "created_at"]
            .iter()
            .any(|c| !mcols.contains(*c))
    {
        return Ok(());
    }
    let pending: HashSet<String> = if columns(conn, "orchestration_v2_legacy_imports")?
        .contains("transcript_imported_at")
    {
        let mut stmt = conn
                .prepare("SELECT thread_id FROM orchestration_v2_legacy_imports WHERE transcript_imported_at IS NULL")
                .map_err(|e| busy_or(e, "reading T3 Code's legacy threads"))?;
        stmt.query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| busy_or(e, "reading T3 Code's legacy threads"))?
            .filter_map(Result::ok)
            .collect()
    } else {
        HashSet::new()
    };
    let sql = format!(
        "SELECT thread_id, project_id, title, created_at, updated_at, {}, {} FROM projection_threads ORDER BY created_at",
        opt(&tcols, "worktree_path"),
        opt(&tcols, "deleted_at")
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| busy_or(e, "reading T3 Code's legacy threads"))?;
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
                ],
            ))
        })
        .map_err(|e| busy_or(e, "reading T3 Code's legacy threads"))?;
    let mut wanted = Vec::new();
    for row in rows {
        let Ok(([id, project, name], [created, updated, worktree, deleted])) = row else {
            *skipped += 1;
            continue;
        };
        if deleted.is_some() || deleted_in_v2.contains(&id) {
            continue;
        }
        let full = threads.len() >= MAX_THREADS;
        match threads.iter_mut().find(|(_, t)| t.id == id) {
            // A v2 shell still waiting for its transcript: its history is v1's, so no session continues it.
            Some((_, t)) if pending.contains(&id) && !messages.contains_key(&id) => {
                t.legacy = true;
                t.instance = None;
                t.native_id = None;
                wanted.push(id);
            }
            Some(_) => {}
            None if full => *skipped += 1,
            None => {
                threads.push((
                    project,
                    Thread {
                        title: title(name),
                        created_ms: ms(created.as_deref()),
                        updated_ms: ms(updated.as_deref()),
                        archived: false,
                        instance: None,
                        native_id: None,
                        cwd: worktree.map(PathBuf::from).unwrap_or_default(),
                        legacy: true,
                        messages: Vec::new(),
                        id: id.clone(),
                    },
                ));
                wanted.push(id);
            }
        }
    }
    let mut count: usize = messages.values().map(Vec::len).sum();
    let mut stmt = conn
        .prepare(
            "SELECT role, text, created_at FROM projection_thread_messages
             WHERE thread_id = ?1 AND role IN ('user', 'assistant') ORDER BY created_at, rowid",
        )
        .map_err(|e| busy_or(e, "reading T3 Code's legacy messages"))?;
    for id in wanted {
        let rows = stmt
            .query_map([&id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                ))
            })
            .map_err(|e| busy_or(e, "reading T3 Code's legacy messages"))?;
        let list = messages.entry(id).or_default();
        for row in rows {
            let Ok((role, text, at)) = row else {
                *skipped += 1;
                continue;
            };
            if count >= MAX_MESSAGES {
                *skipped += 1;
                continue;
            }
            count += 1;
            list.push(Message {
                user: role == "user",
                text: cut(text, MAX_TEXT),
                at_ms: ms(at.as_deref()),
                attachments: 0,
            });
        }
    }
    Ok(())
}
