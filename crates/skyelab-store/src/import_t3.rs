//! Projects and threads brought over from T3 Code: each T3 thread becomes one thread, however often it is imported.

use crate::import::{Imported, insert_imported};
use crate::{NewThread, Project, Store, Thread};
use anyhow::{Context as _, Result};
use rusqlite::{TransactionBehavior, params};
use std::path::Path;

/// Version 31: the T3 Code thread a thread was imported from, and the label of a thread that is history only (it ran
/// under an account other than its folder's, or its session is gone): such a thread can never be continued.
pub(crate) const MIGRATION_V31: &str = "
ALTER TABLE threads ADD COLUMN t3_thread_id TEXT;
ALTER TABLE threads ADD COLUMN history_only TEXT;
CREATE UNIQUE INDEX threads_by_t3_id ON threads(t3_thread_id) WHERE t3_thread_id IS NOT NULL;
";

/// One T3 thread to write.
pub struct T3Thread<'a> {
    pub new: NewThread<'a>,
    pub t3_id: &'a str,
    /// The agent session it continues, when it can.
    pub session: Option<&'a str>,
    /// Set: history only, labelled with the account it ran under.
    pub history_only: Option<&'a str>,
    pub archived_at: Option<i64>,
    /// When it started in T3; `None`: its first event.
    pub created_at: Option<i64>,
    pub updated_at: i64,
    /// `(kind, payload_json, at_ms)`, oldest first.
    pub events: &'a [(&'a str, String, i64)],
}

impl Store {
    /// The project at `path`: brought back if it was removed, else created as `name`. Then each of `scripts`
    /// (`(name, command, setup)`) it doesn't have yet, by name and command, is added.
    pub fn import_t3_project(
        &self,
        name: &str,
        path: &Path,
        scripts: &[(&str, &str, bool)],
    ) -> Result<Project> {
        let project = match self.readd_project(path)? {
            Some(p) => p,
            None => self.create_project(name, path)?,
        };
        let mut have: Vec<(String, String)> = self
            .project_scripts(project.id)?
            .into_iter()
            .map(|s| (s.name, s.command))
            .collect();
        for (name, command, setup) in scripts {
            if !have.iter().any(|(n, c)| n == name && c == command) {
                self.add_project_script(project.id, name, command, *setup)?;
                have.push(((*name).to_owned(), (*command).to_owned()));
            }
        }
        Ok(project)
    }

    /// Writes `threads` in one transaction; each is `None` (nothing written) when its T3 thread or its session
    /// already has a thread.
    pub fn import_t3_threads(&mut self, threads: &[T3Thread]) -> Result<Vec<Option<Thread>>> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut out = Vec::with_capacity(threads.len());
        for t in threads {
            out.push(insert_imported(
                &tx,
                &Imported {
                    new: &t.new,
                    session: t.session,
                    t3_id: Some(t.t3_id),
                    history_only: t.history_only,
                    archived_at: t.archived_at,
                    created_at: t.created_at,
                    at: t.updated_at,
                    events: t.events,
                },
            )?);
        }
        tx.commit().context("saving the imported threads")?;
        Ok(out)
    }

    /// How many threads came from T3 Code.
    pub fn t3_thread_count(&self) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT COUNT(*) FROM threads WHERE t3_thread_id IS NOT NULL",
            params![],
            |r| r.get(0),
        )?)
    }
}
