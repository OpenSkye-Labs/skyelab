//! How a `threads` row reads into a [`Thread`].

use crate::{Project, Thread};
use rusqlite::Row;
use std::path::PathBuf;

/// Version 30: the branch a thread works on in its folder, so its sidebar row names its own branch (#76).
pub(crate) const MIGRATION_V30: &str = "ALTER TABLE threads ADD COLUMN branch TEXT;";

pub(crate) const THREAD_COLS: &str = "id, project_id, title, cwd, account_id, agent_session_id, status, created_at, updated_at, worktree_path, worktree_branch, worktree_base, pr_url, parent_thread_id, permission_mode, pinned_at, archived_at, unread, forked_from, pr_state, side_of, scheduled_task_id, settled_at, snoozed_until, compare_group, limit_resume_at, branch, history_only";

pub(crate) fn thread_from_row(r: &Row) -> rusqlite::Result<Thread> {
    Ok(Thread {
        id: r.get(0)?,
        project_id: r.get(1)?,
        // Hidden bidi and zero-width characters as tokens wherever the title is drawn (#129).
        title: skyelab_core::hidden_text::reveal(&r.get::<_, String>(2)?).into_owned(),
        cwd: PathBuf::from(r.get::<_, String>(3)?),
        account_id: r.get(4)?,
        agent_session_id: r.get(5)?,
        status: r.get(6)?,
        created_at: r.get(7)?,
        updated_at: r.get(8)?,
        worktree_path: r.get::<_, Option<String>>(9)?.map(PathBuf::from),
        worktree_branch: r.get(10)?,
        worktree_base: r.get(11)?,
        pr_url: r.get(12)?,
        parent_thread_id: r.get(13)?,
        permission_mode: r.get(14)?,
        pinned_at: r.get(15)?,
        archived_at: r.get(16)?,
        unread: r.get(17)?,
        forked_from: r.get(18)?,
        pr_state: r.get(19)?,
        side_of: r.get(20)?,
        scheduled_task_id: r.get(21)?,
        settled_at: r.get(22)?,
        snoozed_until: r.get(23)?,
        compare_group: r.get(24)?,
        limit_resume_at: r.get(25)?,
        branch: r.get(26)?,
        history_only: r.get(27)?,
    })
}

pub(crate) fn project_from_row(r: &Row) -> rusqlite::Result<Project> {
    Ok(Project {
        id: r.get(0)?,
        name: r.get(1)?,
        path: PathBuf::from(r.get::<_, String>(2)?),
        created_at: r.get(3)?,
    })
}
