//! A project's scripts (run in its terminal), and the project change each add or delete announces.

use anyhow::{Context, Result};
use rusqlite::{OptionalExtension, params};

use crate::{ProjectScript, Store, expect_one, now_ms, rows};

impl Store {
    /// Oldest first.
    pub fn project_scripts(&self, project_id: i64) -> Result<Vec<ProjectScript>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, project_id, name, command, setup FROM project_scripts WHERE project_id = ?1 ORDER BY id",
        )?;
        let rows = stmt.query_map([project_id], |r| {
            Ok(ProjectScript {
                id: r.get(0)?,
                project_id: r.get(1)?,
                name: r.get(2)?,
                command: r.get(3)?,
                setup: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_project_script(
        &self,
        project_id: i64,
        name: &str,
        command: &str,
        setup: bool,
    ) -> Result<ProjectScript> {
        self.conn
            .execute(
                "INSERT INTO project_scripts (project_id, name, command, setup, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![project_id, name, command, setup, now_ms()],
            )
            .with_context(|| format!("add a script to project {project_id}"))?;
        self.row_changed(rows::RowChange::Project(project_id));
        Ok(ProjectScript {
            id: self.conn.last_insert_rowid(),
            project_id,
            name: name.to_owned(),
            command: command.to_owned(),
            setup,
        })
    }

    pub fn delete_project_script(&self, id: i64) -> Result<()> {
        let project: Option<i64> = self
            .conn
            .query_row(
                "SELECT project_id FROM project_scripts WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .optional()?;
        let n = self
            .conn
            .execute("DELETE FROM project_scripts WHERE id = ?1", [id])?;
        expect_one(n, "project script", id)?;
        if let Some(project) = project {
            self.row_changed(rows::RowChange::Project(project));
        }
        Ok(())
    }
}
