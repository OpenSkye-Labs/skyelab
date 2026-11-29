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

/// How many tracked changes "nothing ticked" commits.
pub(super) fn tracked(c: &Changes) -> usize {
    c.uncommitted.saturating_sub(c.untracked.len())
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

/// What the Commit button will commit: the ticked files, or with none ticked the `tracked` changes (untracked files
/// go in only ticked).
pub(super) fn commit_label(selected: usize, tracked: usize, untracked: usize) -> String {
    let files = |n: usize, what: &str| {
        let s = if n == 1 { "" } else { "s" };
        format!("{n} {what}file{s}")
    };
    match selected {
        0 if tracked > 0 => format!("Commit {}", files(tracked, "changed ")),
        0 if untracked > 0 => "Tick files to commit".to_string(),
        0 => "Nothing to commit".to_string(),
        n => format!("Commit {}", files(n, "")),
    }
}

/// With nothing ticked, the untracked files the commit leaves out.
pub(super) fn untracked_note(selected: usize, untracked: usize) -> Option<String> {
    match (selected, untracked) {
        (0, 1) => Some("1 untracked file not included: tick it to add it".into()),
        (0, n) if n > 1 => Some(format!(
            "{n} untracked files not included: tick them to add them"
        )),
        _ => None,
    }
}
