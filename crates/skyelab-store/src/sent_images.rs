//! The images a user sent with a message, kept with its thread so the message's thumbnails survive a relaunch (#252).
//! Events never hold image bytes (`images.rs`), so they live in their own table: in the store's own file (the data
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

/// One sent image: the message it was sent with (as the timeline shows it), its file name and bytes, and when it was
/// saved (read back only: the images of one send share it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SentImage {
    pub shown: String,
    pub name: String,
    pub data: Vec<u8>,
    pub saved_at: i64,
}

impl Store {
    /// Keeps the images sent with the message `shown` in thread `thread_id`, then drops the oldest kept images past
    /// [`MAX_SENT_IMAGE_BYTES`].
    pub fn save_sent_images(&self, thread_id: i64, images: &[SentImage]) -> Result<()> {
        if images.is_empty() {
            return Ok(());
        }
        let tx = self.conn.unchecked_transaction()?;
        {
            let mut insert = tx.prepare(
                "INSERT INTO sent_images (thread_id, shown, name, data, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            let now = now_ms();
            for i in images {
                insert.execute(params![thread_id, i.shown, i.name, i.data, now])?;
            }
        }
        trim(&tx, MAX_SENT_IMAGE_BYTES)?;
        tx.commit().context("saving sent images")
    }

    /// Thread `thread_id`'s kept images, oldest first.
    pub fn sent_images(&self, thread_id: i64) -> Result<Vec<SentImage>> {
        let mut stmt = self.conn.prepare(
            "SELECT shown, name, data, created_at FROM sent_images WHERE thread_id = ?1 ORDER BY id",
        )?;
        let rows = stmt.query_map([thread_id], |r| {
            Ok(SentImage {
                shown: r.get(0)?,
                name: r.get(1)?,
                data: r.get(2)?,
                saved_at: r.get(3)?,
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

/// Deletes the oldest images until the rest fit in `max_bytes`.
fn trim(conn: &rusqlite::Connection, max_bytes: i64) -> Result<()> {
    conn.execute(
        "DELETE FROM sent_images WHERE id IN (
             SELECT id FROM (
                 SELECT id, SUM(length(data)) OVER (ORDER BY id DESC) AS newer FROM sent_images
             ) WHERE newer > ?1
         )",
        [max_bytes],
    )?;
    Ok(())
}
