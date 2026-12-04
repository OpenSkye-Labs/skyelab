//! `git { at, op }` (1.12) on [`StoreBackend`]: the folder comes from this machine's own store (a thread's folder or
//! its project's), checked by R5's `Reach` before anything is read. Files are read here; the diff, branch and every
//! git action go to the app, which runs the same code its own panels do under the thread's account here.

use std::path::{Component, Path, PathBuf};

use skyelab_protocol::{ChangedFile, ErrorCode, FileStatus, GitAt, GitOp, GitReply, RpcError};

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
        let failed = |e: skyelab_git::Error| RpcError::new(ErrorCode::Internal, format!("{e:#}"));
        match op {
            GitOp::ListDir { path } => crate::thread_files::list(&reach, &dir, &path),
            // The `@` menu's files: named from the folder, each one checked as the Files tab checks its entries.
            GitOp::Files => {
                let files = skyelab_git::project_files(&dir).map_err(failed)?;
                let shown = files.into_iter().filter(|f| {
                    let plain = skyelab_protocol::plain_path(f);
                    plain && reach.keeps(&dir, &dir.join(f))
                });
                Ok(GitReply::Files(
                    shown.take(skyelab_protocol::MAX_LISTED_FILES).collect(),
                ))
            }
            // The Files tab's marks: the diff's files and statuses, by the diff's own folder rule, without the diff.
            GitOp::Status => {
                let s = skyelab_git::status(&dir).map_err(failed)?;
                // git names them from the repo's root; the tree is the folder's, so they go out named from there.
                let prefix = dir.strip_prefix(&root).unwrap_or(Path::new(""));
                let under = |p: &str| {
                    let rel = Path::new(p).strip_prefix(prefix).ok()?.to_str()?;
                    // `/`-separated on the wire; only Windows names a folder with `\\`.
                    Some(match cfg!(windows) {
                        true => rel.replace('\\', "/"),
                        false => rel.to_owned(),
                    })
                };
                let mut files = status_files(&s, keep);
                files.retain_mut(|f| match under(&f.path) {
                    Some(rel) => {
                        f.path = rel;
                        f.old_path = f.old_path.as_deref().and_then(under);
                        true
                    }
                    None => false,
                });
                Ok(GitReply::Status(files))
            }
            GitOp::Branches => {
                let b = skyelab_git::branches(&dir).map_err(failed)?;
                let list = skyelab_protocol::BranchList {
                    current: b.current,
                    local: b.local,
                    elsewhere: b.elsewhere,
                };
                Ok(GitReply::Branches(list.bounded()))
            }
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

/// Changed files with a git status, as the diff names and filters them; an untracked file reads as added.
fn status_files(s: &skyelab_git::Status, keep: impl Fn(&str) -> bool) -> Vec<ChangedFile> {
    let name = |p: &Path| p.to_str().filter(|p| keep(p)).map(str::to_owned);
    let mut out = std::collections::BTreeMap::new();
    for f in s.staged.iter().chain(&s.unstaged) {
        let old = f.orig_path.as_deref().map(name);
        if let (Some(path), None | Some(Some(_))) = (name(&f.path), &old) {
            use skyelab_git::ChangeKind as K;
            let status = match f.kind {
                K::Added => FileStatus::Added,
                K::Modified => FileStatus::Modified,
                K::Deleted => FileStatus::Deleted,
                K::Renamed => FileStatus::Renamed,
                K::Copied => FileStatus::Copied,
                K::TypeChanged => FileStatus::TypeChanged,
                K::Unmerged => FileStatus::Unmerged,
            };
            let old_path = old.flatten();
            out.entry(path.clone()).or_insert(ChangedFile {
                path,
                old_path,
                status,
                binary: false,
            });
        }
    }
    for p in &s.untracked {
        if let Some(path) = name(p) {
            out.entry(path.clone()).or_insert(ChangedFile {
                path,
                old_path: None,
                status: FileStatus::Added,
                binary: false,
            });
        }
    }
    out.into_values()
        .take(skyelab_protocol::MAX_LISTED_FILES)
        .collect()
}

/// The repo `dir` is in, as git itself finds it (the app's diff is named from there): a `.git` entry git doesn't take
/// as a repo, such as an empty folder an agent made, never moves it. Outside a repo, `dir`.
fn repo_root(dir: &Path) -> PathBuf {
    skyelab_git::repo_root(dir)
        .ok()
        .and_then(|r| std::fs::canonicalize(r).ok())
        .unwrap_or_else(|| dir.to_owned())
}
