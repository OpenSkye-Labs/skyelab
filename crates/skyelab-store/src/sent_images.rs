//! The images and text files a user sent with a message, kept with its thread so the message's thumbnails and file
//! chips survive a relaunch (#252, #326), and each send's chips (`sent_messages`). Events never hold file bytes
//! (`images.rs`), so they live in their own tables: in the store's own file (the data
//! dir is owner-only), deleted with their thread by `ON DELETE CASCADE`, and read only when a thread opens. The bytes
//! are stored as sent; the app decodes them through its image limits when it draws them again.

use anyhow::{Context as _, Result};
use rusqlite::params;

use crate::{Store, now_ms};

/// Image bytes the store keeps at most, over every thread. Past it the oldest go first (their messages then show the
/// file name only). A message carries at most 10 files of 5 MB each, so this holds the last five such messages at
/// worst, and hundreds of pasted screenshots.
pub const MAX_SENT_IMAGE_BYTES: i64 = 256 << 20;

/// Version 32: [`Store::save_sent_images`].
pub(crate) const MIGRATION_V32: &str = "
CREATE TABLE IF NOT EXISTS sent_images (
    id         INTEGER PRIMARY KEY,
    thread_id  INTEGER NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
    shown      TEXT NOT NULL,
    name       TEXT NOT NULL,
    data       BLOB NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS sent_images_by_thread ON sent_images(thread_id);
";

/// Version 33: sent files by which send of its text they came with (`nth`; `sent_images` rows, older, have none), and
/// each send's chips. New files go to `sent_files`; `sent_images` is only read and deleted from now.
pub(crate) const MIGRATION_V33: &str = "
CREATE TABLE IF NOT EXISTS sent_files (
    id         INTEGER PRIMARY KEY,
    thread_id  INTEGER NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
    shown      TEXT NOT NULL,
    nth        INTEGER,
    name       TEXT NOT NULL,
    data       BLOB NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS sent_files_by_thread ON sent_files(thread_id);
CREATE TABLE IF NOT EXISTS sent_messages (
    id         INTEGER PRIMARY KEY,
    thread_id  INTEGER NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
    shown      TEXT NOT NULL,
    nth        INTEGER NOT NULL,
    meta       TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS sent_messages_by_thread ON sent_messages(thread_id);
";

/// One sent image or text file: the message it was sent with (as the timeline shows it), which send of that text it
/// was (`None`: saved before version 33), its file name and bytes, and when it was saved (read back only: the files of
/// one send share it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SentImage {
    pub shown: String,
    pub nth: Option<i64>,
    pub name: String,
    pub data: Vec<u8>,
    pub saved_at: i64,
}

/// One send's chips: its message as the timeline shows it, which send of that text it was, and the app's JSON.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SentMessage {
    pub shown: String,
    pub nth: i64,
    pub meta: String,
}

impl Store {
    /// Keeps the files sent with the message `shown` in thread `thread_id`, then drops the oldest kept files past
    /// [`MAX_SENT_IMAGE_BYTES`].
    pub fn save_sent_images(&self, thread_id: i64, images: &[SentImage]) -> Result<()> {
        if images.is_empty() {
            return Ok(());
        }
        let tx = self.conn.unchecked_transaction()?;
        {
            let mut insert = tx.prepare(
                "INSERT INTO sent_files (thread_id, shown, nth, name, data, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            let now = now_ms();
            for i in images {
                insert.execute(params![thread_id, i.shown, i.nth, i.name, i.data, now])?;
            }
        }
        trim(&tx, MAX_SENT_IMAGE_BYTES)?;
        tx.commit().context("saving sent images")
    }

    /// Thread `thread_id`'s kept files, oldest first (rows from before version 33 first, with no `nth`).
    pub fn sent_images(&self, thread_id: i64) -> Result<Vec<SentImage>> {
        let mut stmt = self.conn.prepare(
            "SELECT shown, nth, name, data, created_at FROM (
                 SELECT 0 AS src, id, shown, NULL AS nth, name, data, created_at FROM sent_images WHERE thread_id = ?1
                 UNION ALL
                 SELECT 1, id, shown, nth, name, data, created_at FROM sent_files WHERE thread_id = ?1
             ) ORDER BY src, id",
        )?;
        let rows = stmt.query_map([thread_id], |r| {
            Ok(SentImage {
                shown: r.get(0)?,
                nth: r.get(1)?,
                name: r.get(2)?,
                data: r.get(3)?,
                saved_at: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Which send of the text `shown` the latest stored prompt or steer with that text in thread `thread_id` is (0 for
    /// the first). Counted from stored rows, so a send that failed before it was stored never shifts a later one.
    pub fn sent_nth(&self, thread_id: i64, shown: &str) -> Result<i64> {
        let payload = serde_json::Value::String(shown.to_owned()).to_string();
        let n: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM events WHERE thread_id = ?1 AND kind IN ('prompt', 'steer') AND payload_json = ?2",
            params![thread_id, payload],
            |r| r.get(0),
        )?;
        Ok((n - 1).max(0))
    }

    /// Keeps one send's chips in thread `thread_id`, replacing an earlier row for the same send (`shown`, `nth`).
    pub fn save_sent_message(&self, thread_id: i64, message: &SentMessage) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "DELETE FROM sent_messages WHERE thread_id = ?1 AND shown = ?2 AND nth = ?3",
            params![thread_id, message.shown, message.nth],
        )?;
        tx.execute(
            "INSERT INTO sent_messages (thread_id, shown, nth, meta, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![thread_id, message.shown, message.nth, message.meta, now_ms()],
        )?;
        tx.commit().context("saving a sent message's chips")
    }

    /// The chips kept with event `seq` of thread `thread_id`, a prompt or steer row whose text is `shown`: found by
    /// which send of that text it was, counted from the stored rows before it, as [`Self::sent_nth`] counted it.
    pub fn sent_message_at(&self, thread_id: i64, seq: i64, shown: &str) -> Result<Option<String>> {
        use rusqlite::OptionalExtension as _;
        let payload = serde_json::Value::String(shown.to_owned()).to_string();
        let nth: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM events
             WHERE thread_id = ?1 AND seq < ?2 AND kind IN ('prompt', 'steer') AND payload_json = ?3",
            params![thread_id, seq, payload],
            |r| r.get(0),
        )?;
        Ok(self
            .conn
            .query_row(
                "SELECT meta FROM sent_messages WHERE thread_id = ?1 AND shown = ?2 AND nth = ?3 ORDER BY id DESC",
                params![thread_id, shown, nth],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Thread `thread_id`'s kept sends' chips, oldest first.
    pub fn sent_messages(&self, thread_id: i64) -> Result<Vec<SentMessage>> {
        let mut stmt = self.conn.prepare(
            "SELECT shown, nth, meta FROM sent_messages WHERE thread_id = ?1 ORDER BY id",
        )?;
        let rows = stmt.query_map([thread_id], |r| {
            Ok(SentMessage {
                shown: r.get(0)?,
                nth: r.get(1)?,
                meta: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// [`Self::save_sent_images`] with another bound, for tests.
    #[doc(hidden)]
    pub fn trim_sent_images(&self, max_bytes: i64) -> Result<()> {
        trim(&self.conn, max_bytes)
    }
}

/// Copies thread `from`'s kept chips and files to its fork `to`, for the sends `events` (the fork's copied rows) hold: a
/// send numbered below the copies of its text. A row from before version 33 (no number) goes with any copy of its text.
pub(crate) fn copy_sent(
    conn: &rusqlite::Connection,
    from: i64,
    to: i64,
    events: &[crate::Event],
) -> Result<()> {
    let mut copies: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
    for e in events
        .iter()
        .filter(|e| matches!(e.kind.as_str(), "prompt" | "steer"))
    {
        if let Ok(shown) = serde_json::from_str::<String>(&e.payload_json) {
            *copies.entry(shown).or_default() += 1;
        }
    }
    let copied = |shown: &str, nth: Option<i64>| {
        copies
            .get(shown)
            .is_some_and(|n| nth.is_none_or(|nth| nth < *n))
    };
    let files = conn.prepare(
        "SELECT shown, nth, name, data, created_at FROM (
             SELECT 0 AS src, id, shown, NULL AS nth, name, data, created_at FROM sent_images WHERE thread_id = ?1
             UNION ALL
             SELECT 1, id, shown, nth, name, data, created_at FROM sent_files WHERE thread_id = ?1
         ) ORDER BY src, id",
    )?
    .query_map([from], |r| {
        Ok((r.get::<_, String>(0)?, r.get(1)?, r.get::<_, String>(2)?, r.get::<_, Vec<u8>>(3)?, r.get::<_, i64>(4)?))
    })?
    .collect::<rusqlite::Result<Vec<(String, Option<i64>, _, _, _)>>>()?;
    for (shown, nth, name, data, at) in files.into_iter().filter(|f| copied(&f.0, f.1)) {
        conn.execute(
            "INSERT INTO sent_files (thread_id, shown, nth, name, data, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![to, shown, nth, name, data, at],
        )?;
    }
    let messages = conn
        .prepare("SELECT shown, nth, meta, created_at FROM sent_messages WHERE thread_id = ?1 ORDER BY id")?
        .query_map([from], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (shown, nth, meta, at) in messages.into_iter().filter(|m| copied(&m.0, Some(m.1))) {
        conn.execute(
            "INSERT INTO sent_messages (thread_id, shown, nth, meta, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![to, shown, nth, meta, at],
        )?;
    }
    trim(conn, MAX_SENT_IMAGE_BYTES)
}

/// Deletes the oldest files of both tables (the older table's first) until the rest fit in `max_bytes`.
fn trim(conn: &rusqlite::Connection, max_bytes: i64) -> Result<()> {
    for (table, src) in [("sent_images", 0), ("sent_files", 1)] {
        conn.execute(
            &format!(
                "DELETE FROM {table} WHERE id IN (
                     SELECT id FROM (
                         SELECT src, id, SUM(n) OVER (ORDER BY src DESC, id DESC) AS newer FROM (
                             SELECT 1 AS src, id, length(data) AS n FROM sent_files
                             UNION ALL SELECT 0, id, length(data) FROM sent_images
                         )
                     ) WHERE newer > ?1 AND src = {src}
                 )"
            ),
            [max_bytes],
        )?;
    }
    Ok(())
}
