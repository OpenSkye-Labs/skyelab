//! What the Changes tab may claim for a thread whose folder another thread worked in (`shared_turns`): a
//! shared turn's diff, the whole thread's diff and the default commit ticks keep to the thread's own files.

use super::shared_turns::{self, Shared};
use crate::workspace::changes_model::Scope;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The thread a Changes read is for: its folder, its items' own paths ([`shared_turns::own_paths`]) and the store
/// (which threads a checkpoint belongs to).
pub(crate) struct Attribution {
    pub cwd: PathBuf,
    pub own: Vec<Vec<String>>,
    pub store: crate::workspace::SharedStore,
}

/// `path` with `/` between its parts, as git and [`shared_turns::rel`] write it.
fn slash(path: &Path) -> String {
    let parts: Vec<_> = path.iter().map(|c| c.to_string_lossy()).collect();
    parts.join("/")
}

/// What thread `key` may claim of a read in `scope`, or `None` when it may claim everything: one shared turn, or,
/// for the whole thread and the working tree, every turn once another thread worked in the repo since the thread's
/// first checkpoint. Blocking (git, store).
pub(crate) fn claim(
    dir: &Path,
    key: &str,
    scope: Scope,
    checkpoints: &[skyelab_git::Checkpoint],
    a: &Attribution,
) -> Option<Shared> {
    let aligned =
        a.own.len().saturating_sub(1) == crate::workspace::changes_model::turns(checkpoints).len();
    let mut marks = shared_turns::load(dir, key, &a.cwd, &a.own, aligned);
    if let Scope::Turn(n) = scope {
        return marks.remove(&n);
    }
    let since = checkpoints.iter().find(|c| c.turn == 0)?.time;
    if !shared_turns::others_since(dir, key, since, &a.store) {
        return None;
    }
    let root = shared_turns::repo_root(dir)?;
    Some(Shared {
        own: (a.own.iter().flatten())
            .filter_map(|p| shared_turns::rel(&root, &a.cwd, p))
            .collect(),
        others: marks.into_values().flat_map(|s| s.others).collect(),
    })
}

/// A checkpoint diff kept to `s`'s own files, and the banner saying what was left out or may mix in another
/// thread's changes.
pub(crate) fn keep(
    diffs: Vec<skyelab_git::FileDiff>,
    s: &Shared,
) -> (Vec<skyelab_git::FileDiff>, Option<String>) {
    let all = diffs.len();
    let kept: Vec<_> = diffs
        .into_iter()
        .filter(|d| {
            d.new_path
                .as_ref()
                .or(d.old_path.as_ref())
                .is_some_and(|p| s.own.contains(&slash(p)))
        })
        .collect();
    let hidden = all - kept.len();
    let mut also: Vec<String> = (kept.iter())
        .filter_map(|d| d.new_path.as_ref().or(d.old_path.as_ref()))
        .map(|p| slash(p))
        .filter(|p| s.others.contains(p))
        .collect();
    also.sort();
    let mut note = Vec::new();
    if hidden > 0 {
        note.push(shared_turns::hidden_line(hidden));
    }
    if !also.is_empty() {
        note.push(format!(
            "Also edited by another thread, so the diff can hold its changes too: {}.",
            also.join(", ")
        ));
    }
    (kept, (!note.is_empty()).then(|| note.join(" ")))
}

/// The working tree's "changed by this thread" paths kept to its own files, less any another thread also edited:
/// what Commit ticks by default.
pub(crate) fn keep_ticks(paths: &mut BTreeSet<PathBuf>, s: &Shared) {
    paths.retain(|p| {
        let p = slash(p);
        s.own.contains(&p) && !s.others.contains(&p)
    });
}

/// Why "Rewind to before turn `turn`" is refused.
pub(crate) fn rewind_refusal(turn: u32) -> String {
    format!(
        "Can't rewind: another thread worked in this folder since turn {turn} started, and rewinding would also undo \
         its edits. Nothing was changed. To run threads side by side, give each its own worktree."
    )
}

/// Whether rewinding thread `key` to before `turn` could undo another thread's edits: another thread worked in the
/// repo since that turn's starting checkpoint, or runs a turn there now. Blocking (git, store).
pub(crate) fn rewind_blocked(
    dir: &Path,
    key: &str,
    turn: u32,
    store: &crate::workspace::SharedStore,
) -> bool {
    let checkpoints = skyelab_git::checkpoints(dir, key).unwrap_or_default();
    let bases = skyelab_git::turn_bases(dir, key).unwrap_or_default();
    let start =
        crate::workspace::changes_model::turn_start(&checkpoints, &bases, turn).map(|c| c.time);
    // No starting checkpoint to compare with: can't tell, so it is refused.
    start.is_none_or(|since| shared_turns::others_since(dir, key, since, store))
}
