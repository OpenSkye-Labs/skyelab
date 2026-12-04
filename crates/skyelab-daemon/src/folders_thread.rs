//! A thread's or project's folder for another device (1.12): which folder may be read, and what below it may be listed,
//! diffed, read or committed. Part of `folders.rs`.

use std::path::{Path, PathBuf};

use skyelab_protocol::RpcError;

use super::{Reach, follow, missing, outside, private, real_dir, real_or_as_is, under};

impl Reach {
    /// A thread's or project's folder (1.12), links followed: reachable as `browse_folder` would reach it, or the
    /// thread's own SkyeLab worktree (`own_worktree`): `<project>/.skyelab/worktrees/<name>` (hidden in its project), or
    /// in this machine's data dir. Nothing else is read.
    pub(crate) fn folder(&self, path: &Path, own_worktree: bool) -> Result<PathBuf, RpcError> {
        let dir = real_dir(path).ok_or_else(missing)?;
        let own = |dir: &Path| is_worktree(dir) || self.project_worktree(dir);
        if own_worktree && own(&dir) && !self.denied.iter().any(|d| under(d, &dir)) {
            return Ok(dir);
        }
        match self.root_of(&dir) {
            None => Err(outside()),
            Some(root) if self.private(root, &dir) => Err(private()),
            Some(_) => Ok(dir),
        }
    }

    /// `<folder>/.skyelab/worktrees/<name>` of a reachable folder: where the app makes a thread's worktree.
    fn project_worktree(&self, dir: &Path) -> bool {
        let project = dir
            .parent()
            .and_then(|w| up(w, "worktrees"))
            .and_then(|s| up(s, ".skyelab"));
        project.is_some_and(|p| self.reachable(p))
    }

    /// `full` below a checked `folder` is off limits: not inside it, a hidden part on the way, or inside a denied
    /// folder that `folder` itself isn't in. Compared as the file system does (`under`: any case on macOS and Windows).
    pub(crate) fn private_below(&self, folder: &Path, full: &Path) -> bool {
        if !under(full, folder) {
            return true;
        }
        let rest = full.components().skip(folder.components().count());
        rest.map(|c| c.as_os_str().to_string_lossy().into_owned())
            .any(|c| c.starts_with('.'))
            || (self.denied.iter()).any(|d| under(full, d) && !under(folder, d))
    }

    /// `full` may be shown or committed from `folder`: neither it as named nor where its links lead (followed even when
    /// dangling) is outside the folder, hidden or denied (`private_below`).
    pub(crate) fn keeps(&self, folder: &Path, full: &Path) -> bool {
        !self.private_below(folder, full) && !self.private_below(folder, &follow(full))
    }
}

/// `p`'s parent when `p` is named `name`.
fn up<'a>(p: &'a Path, name: &str) -> Option<&'a Path> {
    (p.file_name()? == name).then(|| p.parent()).flatten()
}

/// Inside SkyeLab's worktrees folder (`skyelab_git`'s, release or debug), where a thread's own worktree lives.
fn is_worktree(dir: &Path) -> bool {
    let Some(data) = dirs::data_dir() else {
        return false;
    };
    ["skyelab", "skyelab-dev"]
        .map(|app| real_or_as_is(data.join(app).join("worktrees")))
        .iter()
        .any(|w| dir.starts_with(w) && dir != w)
}
