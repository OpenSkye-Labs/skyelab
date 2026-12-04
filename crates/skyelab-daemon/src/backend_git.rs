//! `git { at, op }` (1.12) on [`StoreBackend`]: the folder comes from this machine's own store (a thread's folder or
//! its project's), checked by R5's `Reach` before anything is read. Files are read here; the diff, branch and every
//! git action go to the app, which runs the same code its own panels do under the thread's account here.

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
        match op {
            GitOp::ListDir { path } => crate::thread_files::list(&reach, &dir, &path),
            GitOp::ReadFile { path } => crate::thread_files::read(&reach, &dir, &path),
            op => self.agents.git(thread_id, &dir, op),
        }
    }
}
