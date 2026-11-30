//! Which files Commit takes: the ticks it starts from (the thread's files) and what its button says.

use super::changes::ChangesView;
use super::changes_model::{Changes, Scope};
use std::collections::HashSet;
use std::path::PathBuf;

impl ChangesView {
    /// A working-tree read: the ticks follow the thread's files until the user changes one, and again after a
    /// commit; else they keep the user's, less files no longer listed. A turn's list must not touch them.
    pub(super) fn retick(&mut self, c: &Changes) {
        if self.scope != Scope::Working {
            return;
        }
        if self.auto_ticks {
            self.selected = default_ticks(c);
        } else {
            self.selected
                .retain(|p| c.files.iter().any(|f| &f.path == p));
        }
    }
}

/// The files ticked by default: the listed ones the thread changed that have something to commit, an untracked one
/// only when the thread made it. With no checkpoint, the tracked changes; with one that couldn't be read, none.
pub(super) fn default_ticks(c: &Changes) -> HashSet<PathBuf> {
    let tick = |p: &PathBuf| match &c.thread_paths {
        Some(_) if c.untracked.contains(p) => c.thread_added.contains(p),
        Some(thread) => thread.contains(p),
        None if c.checkpoints.is_empty() => !c.untracked.contains(p),
        None => false,
    };
    c.files
        .iter()
        .map(|f| &f.path)
        .filter(|p| c.pending.contains(*p) && tick(p))
        .cloned()
        .collect()
}

/// What the Commit button will commit: exactly the ticked files. `listed` counts the files with something to commit.
pub(super) fn commit_label(selected: usize, listed: usize) -> String {
    match (selected, listed) {
        (0, 0) => "Nothing to commit".to_string(),
        (0, _) => "Tick files to commit".to_string(),
        (1, _) => "Commit 1 file".to_string(),
        (n, _) => format!("Commit {n} files"),
    }
}
