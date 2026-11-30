//! Pin, archive, unread, undoable delete and project removal (schema v7).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::Result;
use rusqlite::{OptionalExtension, params};

use crate::{
    PROJECT_COLS, Project, Store, THREAD_COLS, Thread, expect_one, now_ms, path_str,
    project_from_row, thread_from_row,
};

/// Bookkeeping columns: setting them never bumps `updated_at`, so a pin or a read never reorders threads.
const PINNED: &str = "pinned_at";
const ARCHIVED: &str = "archived_at";
const DELETED: &str = "deleted_at";

impl Store {
    /// Hides a project (or brings it back). Its threads and their audit stay; nothing on disk is touched.
    pub fn set_project_removed(&self, id: i64, removed: bool) -> Result<()> {
        let n = self.conn.execute(
            "UPDATE projects SET removed_at = ?2 WHERE id = ?1",
            params![id, removed.then(now_ms)],
        )?;
        expect_one(n, "project", id)
    }

    /// Folders of removed projects, most recently removed first (Add project offers them again).
    pub fn removed_project_paths(&self) -> Result<Vec<PathBuf>> {
        let mut stmt = self.conn.prepare(
            "SELECT path FROM projects WHERE removed_at IS NOT NULL ORDER BY removed_at DESC, id DESC",
        )?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        Ok(rows
            .collect::<rusqlite::Result<Vec<_>>>()?
            .into_iter()
            .map(PathBuf::from)
            .collect())
    }

    /// The project stored at `path`, brought back if it was removed. `None` when no project has that path.
    pub fn readd_project(&self, path: &Path) -> Result<Option<Project>> {
        let path: PathBuf = path.components().collect();
        let sql = format!(
            "UPDATE projects SET removed_at = NULL WHERE path = ?1 RETURNING {PROJECT_COLS}"
        );
        Ok(self
            .conn
            .query_row(&sql, [path_str(&path)?], project_from_row)
            .optional()?)
    }

    pub fn set_thread_pinned(&self, id: i64, pinned: bool) -> Result<()> {
        self.mark_thread(id, PINNED, pinned)
    }

    /// Archiving (or deleting) cancels a scheduled resume.
    pub fn set_thread_archived(&self, id: i64, archived: bool) -> Result<()> {
        self.mark_thread(id, ARCHIVED, archived)?;
        self.cancel_resume_if(id, archived)
    }

    /// Hides the thread until [`Self::purge_thread`] (or the next open) deletes it; `false` undoes that.
    pub fn set_thread_deleted(&self, id: i64, deleted: bool) -> Result<()> {
        self.mark_thread(id, DELETED, deleted)?;
        self.cancel_resume_if(id, deleted)
    }

    fn cancel_resume_if(&self, id: i64, hidden: bool) -> Result<()> {
        if hidden {
            self.set_limit_resume(id, None)?;
        }
        Ok(())
    }

    /// Puts the thread in a multi-model send's comparison group.
    pub fn set_thread_compare_group(&self, id: i64, group: i64) -> Result<()> {
        let n = self.conn.execute(
            "UPDATE threads SET compare_group = ?2 WHERE id = ?1",
            params![id, group],
        )?;
        expect_one(n, "thread", id)
    }

    /// What each thread's turns cost, from the per-turn usage rows. A thread with no counted turn is left out.
    pub fn thread_costs(&self, ids: &[i64]) -> Result<HashMap<i64, f64>> {
        let mut stmt = self.conn.prepare(
            "SELECT SUM(cost_usd) FROM turn_usage WHERE thread_id = ?1 HAVING COUNT(*) > 0",
        )?;
        let mut out = HashMap::new();
        for &id in ids {
            if let Some(cost) = stmt.query_row([id], |r| r.get(0)).optional()? {
                out.insert(id, cost);
            }
        }
        Ok(out)
    }

    /// When thread `id`'s last turn ended in success with no prompt after it, and how long all its turns ran (the sum
    /// of their results' `duration_ms`). A turn cut off (stored as an error result), a crash mid-turn (a prompt with no
    /// result) or no turn at all is `None`.
    pub fn finished_at(&self, id: i64) -> Result<Option<(i64, i64)>> {
        let last: Option<(Option<bool>, i64)> = self
            .conn
            .query_row(
                "SELECT CASE WHEN kind = 'agent' THEN json_extract(payload_json, '$.Result.is_error') = 0 END,
                        created_at
                 FROM events WHERE thread_id = ?1
                   AND (kind IN ('prompt', 'steer') OR (kind = 'agent' AND payload_json LIKE '{\"Result\":%'))
                 ORDER BY seq DESC LIMIT 1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some(at) = last.and_then(|(ok, at)| (ok == Some(true)).then_some(at)) else {
            return Ok(None);
        };
        let ran: i64 = self.conn.query_row(
            "SELECT COALESCE(SUM(json_extract(payload_json, '$.Result.duration_ms')), 0) FROM events
             WHERE thread_id = ?1 AND kind = 'agent' AND payload_json LIKE '{\"Result\":%'",
            [id],
            |r| r.get(0),
        )?;
        Ok(Some((at, ran)))
    }

    pub fn set_thread_unread(&self, id: i64, unread: bool) -> Result<()> {
        let n = self.conn.execute(
            "UPDATE threads SET unread = ?2 WHERE id = ?1",
            params![id, unread],
        )?;
        expect_one(n, "thread", id)
    }

    /// The thread, unless it is deleted (in its undo window): what may be opened.
    pub fn listed_thread(&self, id: i64) -> Result<Option<Thread>> {
        let sql = format!("SELECT {THREAD_COLS} FROM threads WHERE id = ?1 AND deleted_at IS NULL");
        Ok(self
            .conn
            .query_row(&sql, [id], thread_from_row)
            .optional()?)
    }

    /// Deletes the thread if it is still marked deleted (its undo was not used). Otherwise does nothing.
    /// Returns the purged row (`None`: not a deleted thread, so nothing was purged).
    pub fn purge_thread(&self, id: i64) -> Result<Option<Thread>> {
        let sql =
            format!("SELECT {THREAD_COLS} FROM threads WHERE id = ?1 AND deleted_at IS NOT NULL");
        let row = self
            .conn
            .query_row(&sql, [id], crate::thread_from_row)
            .optional()?;
        self.conn.execute(
            "DELETE FROM threads WHERE id = ?1 AND deleted_at IS NOT NULL",
            [id],
        )?;
        Ok(row)
    }

    fn mark_thread(&self, id: i64, column: &'static str, on: bool) -> Result<()> {
        let sql = format!("UPDATE threads SET {column} = ?2 WHERE id = ?1");
        let n = self.conn.execute(&sql, params![id, on.then(now_ms)])?;
        expect_one(n, "thread", id)
    }

    /// Each listed thread's latest assistant text (its first 400 characters), for the sidebar's preview line, in
    /// `project` or in every project. One query: per thread it walks `events` backwards on the (thread_id, seq) key
    /// and stops at the first text block.
    pub fn last_replies(&self, project: Option<i64>) -> Result<HashMap<i64, String>> {
        let mut stmt = self.conn.prepare(
            "SELECT t.id, (
                SELECT (SELECT substr(json_extract(b.value, '$.text'), 1, 400)
                        FROM json_each(
                            CASE WHEN json_valid(e.payload_json) THEN e.payload_json ELSE '{}' END,
                            '$.Assistant.content') b
                        WHERE json_extract(b.value, '$.type') = 'text'
                          AND trim(json_extract(b.value, '$.text')) <> ''
                        ORDER BY b.key DESC LIMIT 1) AS reply
                FROM events e
                WHERE e.thread_id = t.id AND e.kind = 'agent' AND reply IS NOT NULL
                ORDER BY e.seq DESC LIMIT 1)
             FROM threads t WHERE t.deleted_at IS NULL AND (?1 IS NULL OR t.project_id = ?1)",
        )?;
        let rows = stmt.query_map([project], |r| {
            Ok((r.get(0)?, r.get::<_, Option<String>>(1)?))
        })?;
        let mut out = HashMap::new();
        for row in rows {
            if let (id, Some(text)) = row? {
                out.insert(id, text);
            }
        }
        Ok(out)
    }

    /// `thread`'s latest assistant text, its first `max_chars` characters (the `#` chip's gist). One walk backwards
    /// on the (thread_id, seq) key to the first agent event with text.
    pub fn last_reply(&self, thread: i64, max_chars: usize) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT (SELECT substr(json_extract(b.value, '$.text'), 1, ?2)
                         FROM json_each(
                             CASE WHEN json_valid(e.payload_json) THEN e.payload_json ELSE '{}' END,
                             '$.Assistant.content') b
                         WHERE json_extract(b.value, '$.type') = 'text'
                           AND trim(json_extract(b.value, '$.text')) <> ''
                         ORDER BY b.key DESC LIMIT 1) AS reply
                 FROM events e
                 WHERE e.thread_id = ?1 AND e.kind = 'agent' AND reply IS NOT NULL
                 ORDER BY e.seq DESC LIMIT 1",
                params![thread, max_chars as i64],
                |r| r.get(0),
            )
            .optional()?)
    }
}
