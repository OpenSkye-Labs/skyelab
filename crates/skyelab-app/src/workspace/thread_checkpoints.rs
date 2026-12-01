//! A checkpoint around every agent turn (skyelab-git's hidden refs; the scheme is in docs/decisions.md), so Changes
//! can show what each turn did and rewind to before it. Best effort: a folder that isn't a repo, or a failed
//! snapshot, never stops a turn.

use skyelab_store::Thread;

#[path = "shared_claims.rs"]
pub(crate) mod shared_claims;
#[path = "shared_turns.rs"]
pub(crate) mod shared_turns;
use std::path::Path;

/// The thread's ref name component: its id plus creation time, so two data dirs on one repo never share one.
pub(super) fn key(thread: &Thread) -> String {
    format!("{}-{}", thread.id, thread.created_at)
}

/// The key `thread`'s turns are checkpointed under: none for a side chat. It is read-only and shares its parent's
/// folder, so a diff over its turn would only show edits the parent (or the user) made meanwhile (#153; T3 takes none).
pub(super) fn turn_key(thread: &Thread) -> Option<String> {
    thread.side_of.is_none().then(|| key(thread))
}

/// Right before a turn: the last checkpoint is rewritten to the tree now (checkpoint 0 for a thread's first turn).
pub(super) fn before_turn(cwd: &Path, key: &str) {
    shared_turns::started(cwd, key);
    let last = latest(cwd, key).unwrap_or(0);
    if let Err(e) = skyelab_git::capture_checkpoint(cwd, key, last) {
        note(cwd, &e);
    }
}

/// At a turn's end: the next checkpoint, or none if the turn had no starting one. A turn another thread worked
/// beside also gets its shared marker, with the paths the other threads' edit tools named.
pub(super) fn after_turn(cwd: &Path, key: &str) {
    let others = shared_turns::ended(key);
    let Some(last) = latest(cwd, key) else { return };
    if let Err(e) = skyelab_git::capture_checkpoint(cwd, key, last + 1) {
        return note(cwd, &e);
    }
    let Some(others) = others else { return };
    let Some(root) = shared_turns::repo_root(cwd) else {
        return;
    };
    let others: Vec<String> = others
        .iter()
        .filter_map(|p| shared_turns::rel(&root, cwd, &p.to_string_lossy()))
        .collect();
    if let Err(e) = skyelab_git::mark_shared(cwd, key, last + 1, &others) {
        note(cwd, &e);
    }
}

/// Drops a purged thread's checkpoints, so `git gc` can prune their snapshots. Blocking: run it off the UI thread.
/// A discarded worktree's folder is gone, but its refs live in the project's repo, so that is used instead.
pub(crate) fn forget(thread: &Thread, project: Option<&Path>) {
    let key = key(thread);
    let Err(e) = skyelab_git::delete_checkpoints(&thread.cwd, &key) else {
        return;
    };
    match project {
        Some(p) => {
            if let Err(e) = skyelab_git::delete_checkpoints(p, &key) {
                note(p, &e);
            }
        }
        None => note(&thread.cwd, &e),
    }
}

fn latest(cwd: &Path, key: &str) -> Option<u32> {
    skyelab_git::checkpoints(cwd, key)
        .ok()?
        .last()
        .map(|c| c.turn)
}

fn note(cwd: &Path, e: &skyelab_git::Error) {
    if !matches!(e, skyelab_git::Error::NotARepo(_)) {
        eprintln!("skyelab: no checkpoint for {}: {e}", cwd.display());
    }
}

impl crate::workspace::thread::ThreadView {
    /// A turn ended: its checkpoint is queued behind earlier sends, and before the next turn's starting one. Changes
    /// tabs refresh once it is taken.
    pub(in crate::workspace) fn checkpoint_turn_end(&mut self, cx: &mut gpui::Context<Self>) {
        let Some(t) = &self.thread else { return };
        let Some(key) = turn_key(t) else { return };
        let cwd = t.cwd.clone();
        let prev = self.send_chain.take();
        let work = cx.background_executor().clone();
        self.send_chain = Some(cx.spawn(async move |this, cx| {
            if let Some(prev) = prev {
                prev.await;
            }
            work.spawn(async move { after_turn(&cwd, &key) }).await;
            let _ = this.update(cx, |this, cx| {
                this.load_turn_files(cx);
                cx.emit(crate::workspace::thread::ThreadViewEvent::FilesChanged)
            });
        }));
    }

    /// The files this turn's edit tools name count as the others' edits of every turn running beside it (#160).
    pub(in crate::workspace) fn report_edits(&self, content: &[skyelab_agent::Block]) {
        let Some(t) = &self.thread else { return };
        let Some(key) = turn_key(t) else {
            return;
        };
        let paths: Vec<_> = content
            .iter()
            .filter_map(|b| match b {
                skyelab_agent::Block::ToolUse { name, input, .. } => Some((name, input)),
                _ => None,
            })
            .flat_map(|(name, input)| skyelab_agent::handoff::edited_paths(name, input))
            .map(|p| t.cwd.join(p))
            .collect();
        if !paths.is_empty() {
            shared_turns::edited(&key, paths);
        }
    }
}
