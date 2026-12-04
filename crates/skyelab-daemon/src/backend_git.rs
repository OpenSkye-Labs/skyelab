//! `git { at, op }` (1.12) on [`StoreBackend`]: the folder comes from this machine's own store (a thread's folder or
//! its project's), checked by R5's `Reach` before anything is read. Files are read here; the diff, branch and every
//! git action go to the app, which runs the same code its own panels do under the thread's account here.

use std::path::{Component, Path, PathBuf};

use skyelab_protocol::{ErrorCode, GitAt, GitOp, GitReply, RpcError};

use super::{Agents, StoreBackend};

impl<A: Agents> StoreBackend<A> {
    pub(super) fn serve_git(&self, at: GitAt, op: GitOp) -> Result<GitReply, RpcError> {
        if let Some(why) = op.bad() {
            return Err(RpcError::new(ErrorCode::BadRequest, why));
        }
        let gone = || RpcError::new(ErrorCode::NotFound, "no such thread or project here");
        let (thread_id, folder, own_worktree) = match at {
            GitAt::Thread(id) => {
                let t = self.with_store(|s| s.thread(id))?.ok_or_else(gone)?;
                let own = t.worktree_path.as_deref() == Some(t.cwd.as_path());
                (Some(id), t.cwd, own)
            }
            GitAt::Project(_) if !op.reads() => {
                return Err(RpcError::new(
                    ErrorCode::BadRequest,
                    "commit, push, pull and PRs act on a thread",
                ));
            }
            GitAt::Project(id) => {
                let p = self.with_store(|s| s.project(id))?.ok_or_else(gone)?;
                (None, p.path, false)
            }
        };
        let reach = self.reach()?;
        let dir = reach.folder(&folder, own_worktree)?;
        // git names files from the repo's root, which may be above the folder: only what is in the folder, and not
        // hidden or denied there, is shown or committed (R5's rule, as for the Files tab).
        let root = repo_root(&dir);
        let keep = |rel: &str| {
            let plain = Path::new(rel)
                .components()
                .all(|c| matches!(c, Component::Normal(_)));
            plain && reach.keeps(&dir, &root.join(rel))
        };
        match op {
            GitOp::ListDir { path } => crate::thread_files::list(&reach, &dir, &path),
            GitOp::ReadFile { path } => crate::thread_files::read(&reach, &dir, &path),
            GitOp::Commit { paths, .. } if paths.is_empty() || !paths.iter().all(|p| keep(p)) => {
                Err(RpcError::new(
                    ErrorCode::NotPermitted,
                    "commit names the files to take, all in the thread's folder and none hidden",
                ))
            }
            op => match self.agents.git(thread_id, &dir, op)? {
                GitReply::Changes(c) => Ok(GitReply::Changes(c.retain_files(keep))),
                // Counted here by the diff's own rule, so the footer and the Changes tab always agree.
                GitReply::Branch(mut b) => {
                    b.changed = skyelab_git::status(&dir).ok().map(|s| changed(&s, keep));
                    Ok(GitReply::Branch(b))
                }
                other => Ok(other),
            },
        }
    }
}

/// Files with a change to commit that `keep` takes: a rename only when both its names are taken, as the diff does.
fn changed(s: &skyelab_git::Status, keep: impl Fn(&str) -> bool) -> usize {
    let ok = |p: &Path| p.to_str().is_some_and(&keep);
    let moved = (s.staged.iter().chain(&s.unstaged))
        .filter(|f| ok(&f.path) && f.orig_path.as_deref().is_none_or(ok))
        .map(|f| f.path.as_path());
    let new = s.untracked.iter().map(PathBuf::as_path).filter(|p| ok(p));
    moved
        .chain(new)
        .collect::<std::collections::BTreeSet<_>>()
        .len()
}

/// The repo `dir` is in, as git itself finds it (the app's diff is named from there): a `.git` entry git doesn't take
/// as a repo, such as an empty folder an agent made, never moves it. Outside a repo, `dir`.
fn repo_root(dir: &Path) -> PathBuf {
    skyelab_git::repo_root(dir)
        .ok()
        .and_then(|r| std::fs::canonicalize(r).ok())
        .unwrap_or_else(|| dir.to_owned())
}
