//! Turns that ran while another thread worked in the same repo (#160). Checkpoints cover the whole repo, so such a
//! turn's diff also holds the other thread's edits. For a shared turn SkyeLab lists only the files this thread's own
//! edit tools named, counts the rest without showing them, and refuses a rewind that would undo the other's work.
//!
//! Running turns are tracked here, in memory: a turn start marks itself and every turn already running in its repo
//! as shared, and each edit tool call adds its paths to the other running turns' "others" list. At its end a shared
//! turn writes a marker beside its checkpoint ([`skyelab_git::mark_shared`]), so it stays shared after a restart.

use crate::workspace::thread_model::Item;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[cfg(test)]
#[path = "shared_turns_test.rs"]
mod tests;

struct Running {
    key: String,
    /// The repo root, canonical.
    root: PathBuf,
    shared: bool,
    /// Absolute paths other threads' edit tools named while this turn ran.
    others: BTreeSet<PathBuf>,
}

static RUNNING: Mutex<Vec<Running>> = Mutex::new(Vec::new());

fn running() -> std::sync::MutexGuard<'static, Vec<Running>> {
    // A panic while holding it leaves plain data behind, still fit to read.
    RUNNING.lock().unwrap_or_else(|e| e.into_inner())
}

/// The canonical root of `dir`'s repo. Blocking (git).
pub(crate) fn repo_root(dir: &Path) -> Option<PathBuf> {
    let root = skyelab_git::repo_root(dir).ok()?;
    std::fs::canonicalize(&root).ok().or(Some(root))
}

/// Thread `key`'s turn started in `dir`. Blocking (git): called with its starting checkpoint.
pub(crate) fn started(dir: &Path, key: &str) {
    let Some(root) = repo_root(dir) else { return };
    start_in(&mut running(), key, root);
}

fn start_in(list: &mut Vec<Running>, key: &str, root: PathBuf) {
    list.retain(|r| r.key != key); // a start whose end never came
    let mut shared = false;
    for r in list.iter_mut().filter(|r| r.root == root) {
        r.shared = true;
        shared = true;
    }
    list.push(Running {
        key: key.to_owned(),
        root,
        shared,
        others: BTreeSet::new(),
    });
}

/// Thread `key`'s edit tools named `paths` (absolute): every other turn running in its repo records them.
pub(crate) fn edited(key: &str, paths: Vec<PathBuf>) {
    edited_in(&mut running(), key, paths);
}

fn edited_in(list: &mut [Running], key: &str, paths: Vec<PathBuf>) {
    let Some(root) = list.iter().find(|r| r.key == key).map(|r| r.root.clone()) else {
        return;
    };
    for r in list.iter_mut().filter(|r| r.key != key && r.root == root) {
        r.others.extend(paths.iter().cloned());
    }
}

/// Thread `key`'s turn ended: the others' paths if it was shared, else `None`.
pub(crate) fn ended(key: &str) -> Option<Vec<PathBuf>> {
    ended_in(&mut running(), key)
}

fn ended_in(list: &mut Vec<Running>, key: &str) -> Option<Vec<PathBuf>> {
    let at = list.iter().position(|r| r.key == key)?;
    let r = list.remove(at);
    r.shared.then(|| r.others.into_iter().collect())
}

/// Some thread other than `key` is running a turn in the repo at `root` (canonical).
pub(crate) fn running_elsewhere(root: &Path, key: &str) -> bool {
    running().iter().any(|r| r.key != key && r.root == root)
}

/// The paths each turn's edit tools named (Edit, Write, MultiEdit, NotebookEdit, Codex `apply_patch`; a subagent's
/// calls too), as the agent wrote them: index k is the turn ended by the (k+1)th divider, and the last entry is
/// the turn after the last divider.
pub(crate) fn own_paths(items: &[Item]) -> Vec<Vec<String>> {
    let mut turns = vec![Vec::new()];
    let add = |turns: &mut Vec<Vec<String>>, t: &skyelab_agent::timeline::ToolItem| {
        let last = turns.last_mut().expect("starts with one turn");
        for p in skyelab_agent::handoff::edited_paths(&t.name, &t.raw) {
            if !last.iter().any(|q| q == p) {
                last.push(p.to_owned());
            }
        }
    };
    for item in items {
        match item {
            Item::Tool(t) => add(&mut turns, t),
            Item::Subagent(s) => s.tools.iter().for_each(|t| add(&mut turns, t)),
            Item::Done { .. } => turns.push(Vec::new()),
            _ => {}
        }
    }
    turns
}

/// `path` (absolute, or relative to `cwd`) relative to repo root `root` (canonical), with `/` between parts as git
/// writes it. Blocking: may resolve the folder it is in.
pub(crate) fn rel(root: &Path, cwd: &Path, path: &str) -> Option<String> {
    use std::path::Component;
    let abs = cwd.join(path);
    let plain = |p: &Path| p.components().all(|c| matches!(c, Component::Normal(_)));
    let inside = match abs.strip_prefix(root) {
        Ok(p) if plain(p) => p.to_owned(),
        // Another spelling of the root (`/var` for `/private/var`) or a `..`: resolve the folder it is in.
        _ => {
            let real = std::fs::canonicalize(abs.parent()?)
                .ok()?
                .join(abs.file_name()?);
            real.strip_prefix(root)
                .ok()
                .filter(|p| plain(p))?
                .to_owned()
        }
    };
    let parts: Vec<_> = inside
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// What a shared turn may show, repo-relative.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Shared {
    /// Files this thread's edit tools named in the turn.
    pub own: HashSet<String>,
    /// Files other threads' edit tools named while it ran.
    pub others: HashSet<String>,
}

/// The note on a file both threads' edit tools named: its diff can hold both threads' changes.
pub(crate) const ALSO_EDITED: &str = "also edited by another thread";

/// Thread `key`'s shared turns, by checkpoint turn. `own` is [`own_paths`] of its items; `aligned` says the
/// dividers line up with the checkpointed turns, else no turn's own files are known and a shared turn shows none.
/// Blocking (git).
pub(crate) fn load(
    dir: &Path,
    key: &str,
    cwd: &Path,
    own: &[Vec<String>],
    aligned: bool,
) -> HashMap<u32, Shared> {
    let Ok(marks) = skyelab_git::shared_turns(dir, key) else {
        return HashMap::new();
    };
    let Some(root) = repo_root(dir) else {
        return HashMap::new();
    };
    marks
        .into_iter()
        .map(|(turn, others)| {
            let ix = (turn as usize).checked_sub(1);
            let named = ix.filter(|_| aligned).and_then(|ix| own.get(ix));
            let own = named
                .into_iter()
                .flatten()
                .filter_map(|p| rel(&root, cwd, p))
                .collect();
            (
                turn,
                Shared {
                    own,
                    others: others.into_iter().collect(),
                },
            )
        })
        .collect()
}

/// A shared turn's files: only its own, a file another thread also edited with [`ALSO_EDITED`] instead of counts.
/// Returns them with how many changed files were left out.
pub(crate) fn filter(
    files: Vec<crate::workspace::turn_files::FileStat>,
    shared: &Shared,
) -> (Vec<crate::workspace::turn_files::FileStat>, usize) {
    let all = files.len();
    let kept: Vec<_> = files
        .into_iter()
        .filter(|f| shared.own.contains(&f.rel))
        .map(|mut f| {
            if shared.others.contains(&f.rel) {
                (f.added, f.removed, f.note) = (0, 0, Some(ALSO_EDITED));
            }
            f
        })
        .collect();
    let hidden = all - kept.len();
    (kept, hidden)
}

/// The line under a shared turn's files (and above its diff) for `hidden` files left out.
pub(crate) fn hidden_line(hidden: usize) -> String {
    let files = if hidden == 1 { "file" } else { "files" };
    format!(
        "{hidden} other {files} changed while another thread worked in this folder. They aren't shown because \
         SkyeLab can't tell which thread changed them."
    )
}

/// Another thread worked in `dir`'s repo at or after `since` (Unix seconds), or runs a turn there now: it took a
/// checkpoint then. Threads in another worktree of the repo don't count, side chats never do (they are read-only),
/// and a checkpoint of a thread this data dir doesn't know (another SkyeLab build) counts. Blocking (git, store).
pub(crate) fn others_since(
    dir: &Path,
    key: &str,
    since: i64,
    store: &crate::workspace::SharedStore,
) -> bool {
    let Some(root) = repo_root(dir) else {
        return false;
    };
    if running_elsewhere(&root, key) {
        return true;
    }
    let Ok(all) = skyelab_git::all_checkpoints(dir) else {
        return true; // can't tell: say another thread did
    };
    let late: HashSet<String> = all
        .into_iter()
        .filter(|(k, c)| k != key && c.time >= since)
        .map(|(k, _)| k)
        .collect();
    if late.is_empty() {
        return false;
    }
    let Ok(threads) = crate::workspace::lock(store).and_then(|s| s.list_all_threads()) else {
        return true;
    };
    let known: HashMap<String, PathBuf> = threads
        .iter()
        .map(|t| (super::key(t), t.cwd.clone()))
        .collect();
    late.iter().any(|k| match known.get(k) {
        Some(cwd) => repo_root(cwd).is_none_or(|r| r == root),
        None => true,
    })
}
