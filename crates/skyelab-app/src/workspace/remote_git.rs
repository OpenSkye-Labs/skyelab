//! Another device's `git` call (protocol 1.12), answered here with the Changes tab's own code: its diff
//! (`changes_model::load_scope`), and Commit / Push / Pull / Open PR (`changes_publish::work`) under the thread's
//! recorded account, checked against this machine's binding of its folder, with that account's GitHub login and the
//! hook env allowlist. The daemon already checked the folder (`dir`); the work runs off the UI thread.

use super::Workspace;
use crate::remote::Reply;
use crate::workspace::changes_model::{self, Scope, wire};
use crate::workspace::changes_publish::{Target, work};
use gpui::{AppContext as _, Context};
use skyelab_git::GitHub;
use skyelab_protocol::{BranchInfo, ErrorCode, GitOp, GitReply, RpcError};
use std::path::{Component, Path, PathBuf};

fn refused(code: ErrorCode, message: &str) -> RpcError {
    RpcError::new(code, message)
}

/// A failed read or action, as the client shows it. The daemon cuts every path out before it leaves this machine.
fn failed(e: anyhow::Error) -> RpcError {
    RpcError::new(ErrorCode::Internal, format!("{e:#}"))
}

/// A repo-relative path a client named: never absolute, never climbing out.
fn relative(p: &str) -> Option<PathBuf> {
    let path = PathBuf::from(p);
    path.components()
        .all(|c| matches!(c, Component::Normal(_)))
        .then_some(path)
}

/// Changes a switch would carry or lose that the client can see: any tracked change, or an untracked file with no
/// hidden part in its name.
fn seen_work(s: &skyelab_git::Status) -> bool {
    let hidden = |p: &Path| {
        p.components()
            .any(|c| c.as_os_str().to_string_lossy().starts_with('.'))
    };
    !s.staged.is_empty() || !s.unstaged.is_empty() || s.untracked.iter().any(|p| !hidden(p))
}

/// What a client hears of a failed switch or create: never git's own text, which names files there.
fn switch_refusal(e: &skyelab_git::Error, branch: &str) -> String {
    use skyelab_git::Error as E;
    match e {
        E::BranchExists(_) => format!("a branch named {branch} already exists there"),
        E::InvalidBranch(_) => "that isn't a branch name git takes".into(),
        // Our own checks' words name only the branch: no branch by that name, or it's checked out elsewhere.
        E::Invalid(why) => why.clone(),
        _ => {
            "git couldn't switch there (a file there would be overwritten, or the checkout failed)"
                .into()
        }
    }
}

fn branch(dir: &Path) -> BranchInfo {
    BranchInfo {
        repo: skyelab_git::repo_root(dir).is_ok(),
        branch: skyelab_git::current_branch(dir).ok().flatten(),
        ahead_behind: skyelab_git::ahead_behind(dir).ok().flatten(),
        // Counted by the daemon, by the diff's own folder rule.
        changed: None,
    }
}

impl Workspace {
    /// The footer picker's switch or create on another device: as the local picker does it, refused while the
    /// thread's agent works (a turn, or background work between turns) and, for a switch, while the folder has
    /// uncommitted changes (the local picker asks first; across machines nothing is stashed or carried unasked).
    fn remote_switch(
        &self,
        row: Option<&skyelab_store::Thread>,
        branch: String,
        create: bool,
        cx: &mut Context<Self>,
    ) -> Result<gpui::Task<Result<GitReply, RpcError>>, RpcError> {
        let t = row
            .ok_or_else(|| refused(ErrorCode::BadRequest, "switching branches acts on a thread"))?;
        if t.worktree_path.is_some() {
            return Err(refused(
                ErrorCode::BadRequest,
                "a worktree thread's branch is its own: it doesn't switch",
            ));
        }
        // Any thread in this folder (not only this one): a switch rewrites the checkout under every agent there.
        let running = |status: &str| {
            use crate::ui::Status;
            matches!(Status::parse(status), Status::Starting | Status::Running)
        };
        // By the real folder, across every project: another project can hold the same checkout through a link.
        let Ok(folder) = std::fs::canonicalize(&t.cwd) else {
            return Err(refused(
                ErrorCode::NotFound,
                "that thread's folder is gone on this machine",
            ));
        };
        let same =
            |cwd: &Path| std::fs::canonicalize(cwd).ok().as_deref() == Some(folder.as_path());
        let rows = crate::workspace::lock(&self.backend.store).and_then(|s| s.list_all_threads());
        let Ok(rows) = rows else {
            return Err(refused(
                ErrorCode::Internal,
                "couldn't read this machine's threads",
            ));
        };
        let row_busy =
            rows.iter().any(|r| same(&r.cwd) && running(&r.status)) || running(&t.status);
        let busy = (rows.iter().chain([t]))
            .filter(|r| same(&r.cwd))
            .filter_map(|r| self.open_view(r.id, cx))
            .any(|v| {
                let v = v.read(cx);
                v.working() || v.holds_background_work()
            });
        if busy || row_busy {
            return Err(refused(
                ErrorCode::BadRequest,
                "the agent is working in this folder: stop it before switching branches",
            ));
        }
        let dir = t.cwd.clone();
        Ok(cx.background_spawn(async move {
            // Uncommitted work the client can see is never carried or lost for another device. A hidden untracked
            // file (left out of its Files tab and count) stays where it is, as git leaves it; one git would overwrite
            // still fails the switch, with fixed words.
            let done = match skyelab_git::status(&dir).map(|s| seen_work(&s)) {
                Ok(true) => Err(skyelab_git::Error::Dirty(dir.clone())),
                Ok(false) if create => skyelab_git::create_branch(&dir, &branch),
                Ok(false) => skyelab_git::switch_branch(&dir, &branch, skyelab_git::OnDirty::Carry),
                Err(e) => Err(e),
            };
            match done {
                Ok(()) => Ok(GitReply::Done {
                    note: format!("On {branch}"),
                }),
                Err(skyelab_git::Error::Dirty(_)) => Err(refused(
                    ErrorCode::BadRequest,
                    "this folder has uncommitted changes there: commit or stash them before switching",
                )),
                // Fixed words: git's own lists the files it would overwrite, hidden ones included.
                Err(e) => Err(refused(ErrorCode::BadRequest, &switch_refusal(&e, &branch))),
            }
        }))
    }

    pub(in crate::workspace) fn remote_git(
        &mut self,
        thread_id: Option<i64>,
        dir: PathBuf,
        op: GitOp,
        reply: Reply<GitReply>,
        cx: &mut Context<Self>,
    ) {
        let row = match thread_id {
            None => None,
            Some(id) => {
                match crate::workspace::lock(&self.backend.store).and_then(|s| s.thread(id)) {
                    Ok(Some(t)) => Some(t),
                    _ => {
                        let _ =
                            reply.send(Err(refused(ErrorCode::NotFound, "no such thread here")));
                        return;
                    }
                }
            }
        };
        // The daemon checked `dir` as the thread's folder: a row moved since is refused, never followed.
        if let Some(t) = &row
            && std::fs::canonicalize(&t.cwd).ok().as_deref() != Some(dir.as_path())
        {
            let _ = reply.send(Err(refused(
                ErrorCode::NotFound,
                "that thread's folder changed on this machine",
            )));
            return;
        }
        let branch_dir = dir.clone();
        let base = row.as_ref().and_then(|t| t.worktree_base.clone());
        let key = row.as_ref().map(crate::workspace::thread_checkpoints::key);
        let changes = move |ws: bool, only: Option<PathBuf>| {
            changes_model::load_scope(
                &dir,
                base.as_deref(),
                Scope::Working,
                key.as_deref(),
                ws,
                None,
            )
            .map(|c| GitReply::Changes(wire::to_wire(&c, only.as_deref())))
            .map_err(failed)
        };
        let create = matches!(op, GitOp::CreateBranch { .. });
        let task = match op {
            GitOp::Changes { ignore_whitespace } => {
                cx.background_spawn(async move { changes(ignore_whitespace, None) })
            }
            GitOp::FileDiff {
                path,
                ignore_whitespace,
            } => {
                let Some(only) = relative(&path) else {
                    let _ = reply.send(Err(refused(
                        ErrorCode::BadRequest,
                        "not a path in the repo",
                    )));
                    return;
                };
                cx.background_spawn(async move { changes(ignore_whitespace, Some(only)) })
            }
            GitOp::Branch => {
                cx.background_spawn(async move { Ok(GitReply::Branch(branch(&branch_dir))) })
            }
            GitOp::Switch { branch } | GitOp::CreateBranch { branch } => {
                match self.remote_switch(row.as_ref(), branch, create, cx) {
                    Ok(task) => task,
                    Err(e) => {
                        let _ = reply.send(Err(e));
                        return;
                    }
                }
            }
            GitOp::ListDir { .. }
            | GitOp::ReadFile { .. }
            | GitOp::Files
            | GitOp::Status
            | GitOp::Branches => {
                let _ = reply.send(Err(refused(ErrorCode::BadRequest, "not an app call")));
                return;
            }
            write => {
                let Some(t) = row else {
                    let _ = reply.send(Err(refused(
                        ErrorCode::BadRequest,
                        "commit, push, pull and PRs act on a thread",
                    )));
                    return;
                };
                let target = Target {
                    dir: t.cwd.clone(),
                    config: self.config.clone(),
                    account_id: t.account_id.clone(),
                    thread_id: t.id,
                    store: self.backend.store.clone(),
                    gh_dir: None,
                };
                match self.remote_git_write(target, write, cx) {
                    Ok(task) => task,
                    Err(e) => {
                        let _ = reply.send(Err(e));
                        return;
                    }
                }
            }
        };
        cx.background_spawn(async move {
            let _ = reply.send(task.await);
        })
        .detach();
    }

    /// Commit, Push, Pull or Open PR as the Changes tab runs them, off the UI thread.
    fn remote_git_write(
        &self,
        mut target: Target,
        op: GitOp,
        cx: &mut Context<Self>,
    ) -> Result<gpui::Task<Result<GitReply, RpcError>>, RpcError> {
        let gh_bin = crate::workspace::gh_bin(cx);
        let accounts_file = cx
            .try_global::<crate::workspace::AccountsFile>()
            .map(|f| f.0.clone());
        let github = !matches!(op, GitOp::Commit { .. });
        if let GitOp::Commit { paths, .. } = &op
            && paths.iter().any(|p| relative(p).is_none())
        {
            return Err(refused(ErrorCode::BadRequest, "not a path in the repo"));
        }
        Ok(cx.background_spawn(async move {
            work::prepare(&mut target, github, accounts_file.as_deref()).map_err(failed)?;
            let gh = (target.gh_dir.as_deref()).map(|config_dir| GitHub {
                gh: &gh_bin,
                config_dir,
            });
            let note =
                |n: anyhow::Result<String>| n.map(|note| GitReply::Done { note }).map_err(failed);
            match op {
                GitOp::Commit {
                    message,
                    paths,
                    tree,
                } => {
                    let paths = paths.iter().map(PathBuf::from).collect();
                    note(work::commit(&target, &message, Some(paths), Some(tree)))
                }
                GitOp::Push => note(work::push(&target, gh)),
                GitOp::Pull => note(work::pull(&target, gh)),
                GitOp::CreatePr { title, body } => work::open_pr(&target, gh, &title, &body)
                    .map(|url| GitReply::PrOpened { url })
                    .map_err(failed),
                _ => Err(refused(ErrorCode::BadRequest, "not a git action")),
            }
        }))
    }
}
