//! A folder that isn't in a git repo yet: watched until one appears there (`git init`, a clone).

use std::path::Path;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Instant;

use notify::{Config, RecommendedWatcher, RecursiveMode, Watcher};

use super::{MAX_WAIT, Mode, Msg, QUIET, Ready, State, set_ready};

/// Watches `dir`'s own entries until it is in a git repo (read again once its events go quiet, so a `git init` has
/// finished); `None` when stopped first or `dir` can't be watched. `ready` turns `false` only once the watch is in
/// place, so a repo made after that is always seen.
// shortcut: a repo made in a parent folder (`git init ..`) isn't noticed until the views open again; watch the
// parents too if that turns up.
pub(super) fn wait_for_repo(
    dir: &Path,
    mode: Mode,
    config: Config,
    tx: &mpsc::Sender<Msg>,
    rx: &mpsc::Receiver<Msg>,
    ready: &Ready,
) -> Option<State> {
    let tx = tx.clone();
    let mut watcher = RecommendedWatcher::new(
        move |e| {
            let _ = tx.send(Msg::Event(e));
        },
        config,
    )
    .ok()?;
    watcher.watch(dir, RecursiveMode::NonRecursive).ok()?;
    let dot_git = dir.join(".git");
    let mut git_watched = false;
    // `git init` makes `.git` (one event here) and fills it later: its HEAD can land after a check, with no event in
    // `dir` to check again. So once `.git` is there, its own entries are watched too, before each check reads it.
    let mut check = || {
        // inotify drops a deleted `.git`'s watch: one made again (a clone retried) is watched again.
        if !dot_git.exists() {
            git_watched = false;
        } else if !git_watched {
            git_watched = watcher.watch(&dot_git, RecursiveMode::NonRecursive).is_ok();
        }
        State::open(dir, mode)
    };
    // A repo made before the watch was in place sent it no event.
    if let Some(s) = check() {
        return Some(s);
    }
    set_ready(ready, false);
    // The first event since the last check: after `QUIET` without one, or `MAX_WAIT` into a stream, it checks.
    let mut first: Option<Instant> = None;
    loop {
        if first.is_some_and(|f| f.elapsed() >= MAX_WAIT) {
            first = None;
            if let Some(s) = check() {
                return Some(s);
            }
        }
        let msg = match first {
            None => rx.recv().ok(),
            Some(f) => {
                let wait = QUIET.min((f + MAX_WAIT).saturating_duration_since(Instant::now()));
                match rx.recv_timeout(wait) {
                    Ok(m) => Some(m),
                    Err(RecvTimeoutError::Timeout) => {
                        first = None;
                        if let Some(s) = check() {
                            return Some(s);
                        }
                        continue;
                    }
                    Err(RecvTimeoutError::Disconnected) => None,
                }
            }
        };
        match msg {
            None | Some(Msg::Stop) => return None,
            Some(Msg::Event(_)) => {
                first.get_or_insert_with(Instant::now);
            }
        }
    }
}
