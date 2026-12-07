//! Turns that ran while another thread worked in the same repo. Checkpoints cover the whole repo, so such a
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
    std::fs::canonicalize(skyelab_git::repo_root(dir).ok()?).ok()
}

/// Thread `key`'s turn started in `dir`. Blocking (git): called with its starting checkpoint, before the agent gets
/// the prompt. While a rewind holds the repo ([`hold_for_rewind`]) it waits, so no turn writes beside the rewind.
pub(crate) fn started(dir: &Path, key: &str) {
    let Some(root) = repo_root(dir) else { return };
    start_when_free(key, root);
}

fn start_when_free(key: &str, root: PathBuf) {
    loop {
        let mut list = running();
        if !rewinding().contains(&root) {
            return start_in(&mut list, key, root);
        }
        drop(list);
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// Repo roots a rewind is checking and writing now. Locked after `RUNNING` when both are.
static REWINDING: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

fn rewinding() -> std::sync::MutexGuard<'static, Vec<PathBuf>> {
    REWINDING.lock().unwrap_or_else(|e| e.into_inner())
}

/// Held from a rewind's claim check through its last write: turn starts in the repo wait until it drops.
pub(crate) struct RewindHold(PathBuf);

impl Drop for RewindHold {
    fn drop(&mut self) {
        let mut held = rewinding();
        if let Some(at) = held.iter().position(|r| *r == self.0) {
            held.remove(at);
        }
    }
}

/// Holds `dir`'s repo for a rewind: refused while a turn runs there or another rewind holds it. Blocking (git).
/// Waits up to `limit` for thread `key`'s own turn to leave the running list. A stopped turn shows as ended before
/// its end checkpoint is taken and counted (`after_turn`, off the UI thread); a rewind asked at that moment waits for
/// it rather than refusing. `false`: still running.
pub(crate) fn settle(key: &str, limit: std::time::Duration) -> bool {
    let until = std::time::Instant::now() + limit;
    loop {
        if !running().iter().any(|r| r.key == key) {
            return true;
        }
        if std::time::Instant::now() >= until {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

pub(crate) fn hold_for_rewind(dir: &Path) -> anyhow::Result<RewindHold> {
    let root = repo_root(dir).ok_or_else(|| anyhow::anyhow!("the folder isn't a git repo"))?;
    hold_root(root)
}

fn hold_root(root: PathBuf) -> anyhow::Result<RewindHold> {
    let list = running();
    if list.iter().any(|r| r.root == root) {
        anyhow::bail!("a turn is running in this folder; rewind once it ends");
    }
    let mut held = rewinding();
    if held.contains(&root) {
        anyhow::bail!("another rewind is writing this folder's files");
    }
    held.push(root.clone());
    Ok(RewindHold(root))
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

/// [`ended`], and a queued turn already running on at once: one lock, so a rewind never finds the repo free between.
/// Blocking (git).
pub(crate) fn ended_and_next(dir: &Path, key: &str) -> Option<Vec<PathBuf>> {
    let root = repo_root(dir);
    let mut list = running();
    let others = ended_in(&mut list, key);
    if let Some(root) = root {
        start_in(&mut list, key, root);
    }
    others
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

/// The paths each turn's edit tools named (`edited_paths`; a subagent's calls too), as the agent wrote them: index k
/// is the turn ended by the (k+1)th divider, and the last entry is the turn after the last divider.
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
/// writes it. The agent names `path`, so it is read as text only, never looked up on disk (a path on a network mount
/// could hang or reach out); only `cwd`, the thread's own folder, is resolved.
pub(crate) fn rel(root: &Path, cwd: &Path, path: &str) -> Option<String> {
    use std::path::Component;
    let real_cwd = std::fs::canonicalize(cwd).unwrap_or_else(|_| cwd.to_owned());
    let abs = cwd.join(path);
    let abs = abs
        .strip_prefix(cwd)
        .map_or(abs.clone(), |r| real_cwd.join(r));
    let mut plain = PathBuf::new();
    for c in abs.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                plain.pop();
            }
            c => plain.push(c),
        }
    }
    let parts: Vec<_> = (plain.strip_prefix(root).ok()?.components())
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
