//! Threads made from existing agent sessions: one per session across every project, never two (nested projects
//! can both list a session).

use crate::{NewThread, Store, THREAD_COLS, Thread, images, path_str, thread_from_row};
use anyhow::{Context as _, Result};
use rusqlite::{OptionalExtension as _, TransactionBehavior, params};
use std::collections::HashSet;
use std::path::Path;

impl Store {
    /// Agent session ids that already have a thread in any project: imported (even if resuming changed the thread's
    /// session id since), or started there.
    pub fn session_ids(&self) -> Result<HashSet<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT agent_session_id FROM threads WHERE agent_session_id IS NOT NULL
             UNION SELECT imported_session FROM threads WHERE imported_session IS NOT NULL",
        )?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Whether a thread other than `thread_id` is running agent session `session_id` (starting or running): a second
    /// resume of it would run two agents on one session.
    // shortcut: `idle` (an agent alive between turns) isn't counted, since a crashed run leaves it on the row and
    // `open` doesn't clear it; count it once `open` resets stale idle rows.
    pub fn session_busy_elsewhere(&self, thread_id: i64, session_id: &str) -> Result<bool> {
        let mut stmt = self.conn.prepare(
            "SELECT status FROM threads WHERE id != ?1 AND (agent_session_id = ?2 OR imported_session = ?2)",
        )?;
        let statuses = stmt.query_map(params![thread_id, session_id], |r| r.get::<_, String>(0))?;
        for status in statuses {
            if skyelab_core::delegation::is_busy(&status?) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether another thread sharing worktree `path` (a fork or handoff runs in its source's) has an agent starting
    /// or running: removing the worktree would pull the folder out from under it.
    pub fn worktree_busy_elsewhere(&self, thread_id: i64, path: &Path) -> Result<bool> {
        let mut stmt = self.conn.prepare(
            "SELECT status FROM threads WHERE id != ?1 AND worktree_path = ?2 AND deleted_at IS NULL",
        )?;
        let statuses = stmt.query_map(params![thread_id, path_str(path)?], |r| {
            r.get::<_, String>(0)
        })?;
        for status in statuses {
            if skyelab_core::delegation::is_busy(&status?) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Creates a thread that continues agent session `session_id`, with `events` (`(kind, payload_json, at_ms)`) as
    /// its history; the thread starts at its first event and was last updated `at`. `None`, writing nothing, when
    /// any project already has a thread for that session.
    pub fn import_thread(
        &mut self,
        new: &NewThread,
        session_id: &str,
        at: i64,
        events: &[(&str, String, i64)],
    ) -> Result<Option<Thread>> {
        // IMMEDIATE: two imports of one session can't both see it missing.
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let thread = insert_imported(
            &tx,
            &Imported {
                new,
                session: Some(session_id),
                t3_id: None,
                history_only: None,
                archived_at: None,
                created_at: None,
                at,
                events,
            },
        )?;
        tx.commit()?;
        Ok(thread)
    }
}

/// A thread made from history kept elsewhere: an agent session, or a T3 Code thread.
pub(crate) struct Imported<'a> {
    pub new: &'a NewThread<'a>,
    /// The agent session it continues; `None` for history only.
    pub session: Option<&'a str>,
    /// The T3 Code thread it came from.
    pub t3_id: Option<&'a str>,
    /// Set: it can never be continued, and this says the account it ran under.
    pub history_only: Option<&'a str>,
    pub archived_at: Option<i64>,
    /// When it started; `None`: its first event.
    pub created_at: Option<i64>,
    /// Its last update.
    pub at: i64,
    /// `(kind, payload_json, at_ms)`, oldest first.
    pub events: &'a [(&'a str, String, i64)],
}

/// Writes `t` inside `tx`. `None`, writing nothing, when its session or T3 thread already has a thread anywhere.
pub(crate) fn insert_imported(tx: &rusqlite::Transaction, t: &Imported) -> Result<Option<Thread>> {
    let taken = tx
        .query_row(
            "SELECT 1 FROM threads WHERE (?1 IS NOT NULL AND (agent_session_id = ?1 OR imported_session = ?1))
                OR (?2 IS NOT NULL AND t3_thread_id = ?2)",
            params![t.session, t.t3_id],
            |_| Ok(()),
        )
        .optional()?;
    if taken.is_some() {
        return Ok(None);
    }
    // The usage trigger counts only events after the thread's start, so the row starts after the history while it
    // goes in, then moves back to the first event: imported turns are not new usage.
    let after = t.events.iter().map(|e| e.2).fold(t.at, i64::max);
    let new = t.new;
    tx.execute(
        "INSERT INTO threads (project_id, title, cwd, account_id, status, created_at, updated_at, title_source,
                              agent_session_id, imported_session, t3_thread_id, history_only, archived_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'import', ?8, ?8, ?9, ?10, ?11)",
        params![
            new.project_id,
            new.title,
            path_str(new.cwd)?,
            new.account_id,
            new.status,
            after,
            t.at,
            t.session,
            t.t3_id,
            t.history_only,
            t.archived_at
        ],
    )
    .with_context(|| format!("import thread {}", new.title))?;
    let id = tx.last_insert_rowid();
    for (seq, (kind, payload, created)) in t.events.iter().enumerate() {
        // Image bytes become a placeholder, as `append_event` stores them.
        let slim = images::omit_images(payload);
        let payload = slim.as_deref().unwrap_or(payload);
        tx.execute(
            "INSERT INTO events (thread_id, seq, kind, payload_json, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, seq as i64 + 1, kind, payload, created],
        )?;
    }
    tx.execute(
        "UPDATE threads SET created_at = ?2 WHERE id = ?1",
        params![
            id,
            t.created_at
                .unwrap_or_else(|| t.events.first().map_or(t.at, |e| e.2))
        ],
    )?;
    let sql = format!("SELECT {THREAD_COLS} FROM threads WHERE id = ?1");
    Ok(Some(tx.query_row(&sql, [id], thread_from_row)?))
}
