//! What Commit, Push, Pull and Open PR run, off the UI thread: the Changes tab's buttons here and another device's
//! `git` calls (protocol 1.12) run these same steps, under the thread's recorded account, checked in its folder.

use super::Target;
use crate::workspace::changes_hooks::{hook_env, hooks_note};
use crate::workspace::lock;
use crate::workspace::worktree::push_account;
use anyhow::{Context as _, Result};
use skyelab_git::GitHub;
use std::path::{Path, PathBuf};

/// accounts.toml as saved right now, like an agent launch (an outside edit may have changed it): the thread's account
/// must still be allowed in the folder, and an action that needs GitHub gets that account's gh config dir.
pub(in crate::workspace) fn prepare(
    target: &mut Target,
    github: bool,
    accounts_file: Option<&Path>,
) -> Result<()> {
    target.config = crate::workspace::accounts_now(accounts_file, &target.config);
    push_account(&target.config, &target.dir, &target.account_id)?;
    if github {
        target.gh_dir = Some(target.config.account_github_dir(&target.account_id)?);
    }
    Ok(())
}

/// Commits the ticked `paths` (empty: every change), only while the tree is still `tree`, the one shown.
pub(in crate::workspace) fn commit(
    t: &Target,
    message: &str,
    paths: Option<Vec<PathBuf>>,
    tree: Option<String>,
) -> Result<String> {
    let paths = paths.context("nothing to commit: tick the files to commit")?;
    let tree = tree
        .context("the files were changing while the Changes tab loaded; refresh it, then commit")?;
    let (env, hooks) = hook_env(&t.config, &t.dir, &t.account_id)?;
    let sha = skyelab_git::commit(
        &t.dir,
        message,
        &paths,
        &env,
        hooks == Some(true),
        Some(&tree),
    )?;
    Ok(hooks_note(
        format!("Committed {}", sha.get(..8).unwrap_or(&sha)),
        hooks,
    ))
}

pub(in crate::workspace) fn push(t: &Target, gh: Option<GitHub>) -> Result<String> {
    let (env, hooks) = hook_env(&t.config, &t.dir, &t.account_id)?;
    let gh = gh.context("no GitHub login")?;
    let to = skyelab_git::push_with(&t.dir, &gh, &env, hooks == Some(true))?;
    Ok(hooks_note(format!("Pushed to {to}"), hooks))
}

/// Fetches and fast-forwards to the upstream; refused when the tree is dirty or the branch diverged.
pub(in crate::workspace) fn pull(t: &Target, gh: Option<GitHub>) -> Result<String> {
    let (env, hooks) = hook_env(&t.config, &t.dir, &t.account_id)?;
    let gh = gh.context("no GitHub login")?;
    let note = skyelab_git::pull_ff(&t.dir, &gh, &env, hooks == Some(true))?;
    Ok(hooks_note(note, hooks))
}

/// Opens the PR and records its link on the thread.
pub(in crate::workspace) fn open_pr(
    t: &Target,
    gh: Option<GitHub>,
    title: &str,
    body: &str,
) -> Result<String> {
    let url = skyelab_git::create_pr(&t.dir, &gh.context("no GitHub login")?, title, body)?;
    let saved = lock(&t.store).and_then(|s| s.set_thread_pr_url(t.thread_id, Some(&url)));
    saved.map(|()| url.clone()).map_err(|e| {
        e.context(format!(
            "opened {url}, but saving the link on the thread failed"
        ))
    })
}
