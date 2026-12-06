//! This machine's accounts.toml as listings read it, and project and thread rows as clients see them.

use std::path::{Path, PathBuf};

use skyelab_core::AccountsConfig;
use skyelab_protocol::{PREVIEW_CHARS, Project, ScriptRef, ShellDelta, Thread, ThreadRow};
use skyelab_store::{RowChange, Store};

/// Read on each listing, so a label edited in Settings shows on the next one. A file that doesn't load gives
/// no labels, never stale ones.
pub(super) fn accounts(path: Option<&Path>) -> AccountsConfig {
    let Some(path) = path else {
        return AccountsConfig::default();
    };
    AccountsConfig::load(path).unwrap_or_else(|e| {
        eprintln!("skyelab-daemon: no account labels: {e:#}");
        AccountsConfig::default()
    })
}

/// A project's scripts as another device lists them (1.13): names only, the commands stay here.
fn script_refs(store: &Store, project_id: i64) -> anyhow::Result<Vec<ScriptRef>> {
    Ok(store
        .project_scripts(project_id)?
        .into_iter()
        .map(|s| ScriptRef {
            id: s.id,
            name: s.name,
        })
        .collect())
}

/// Every listed project with its scripts.
pub(super) fn projects_with_scripts(
    store: &Store,
) -> anyhow::Result<Vec<(skyelab_store::Project, Vec<ScriptRef>)>> {
    store
        .list_projects()?
        .into_iter()
        .map(|p| {
            let scripts = script_refs(store, p.id)?;
            Ok((p, scripts))
        })
        .collect()
}

/// `provider`: the kind of account the folder resolves to here (1.10), so a client lists that provider's models.
pub(super) fn wire_project(
    p: skyelab_store::Project,
    scripts: Vec<ScriptRef>,
    accounts: &AccountsConfig,
    secret: Option<&str>,
) -> Project {
    let account = accounts.default_for(&p.path);
    let provider = account.map(|a| a.provider.label().to_lowercase());
    Project {
        provider,
        account_id: account.and_then(|a| skyelab_core::published_id::publish(&a.id, secret)),
        id: p.id,
        name: p.name,
        // The store only accepts UTF-8 paths, so this is lossless.
        path: p.path.to_string_lossy().into_owned(),
        created_at: p.created_at,
        scripts,
    }
}

/// A store row as clients see it. `preview` is already cut to `PREVIEW_CHARS` by the store.
pub(super) fn wire_thread(
    t: skyelab_store::Thread,
    preview: Option<String>,
    accounts: &AccountsConfig,
    from: Option<skyelab_store::DelegatedOrigin>,
    secret: Option<&str>,
) -> Thread {
    // No '@' leaves this machine: an email-shaped id goes out keyed, and a label or history note holding one stays here.
    let plain = |s: &String| !s.contains('@');
    let path = |p: Option<PathBuf>| p.map(|p| p.to_string_lossy().into_owned());
    Thread {
        id: t.id,
        project_id: t.project_id,
        title: t.title,
        account_label: accounts
            .accounts
            .iter()
            .find(|a| a.id == t.account_id)
            .map(|a| a.label.clone())
            // History only: the account it ran under, as this machine shows it.
            .or_else(|| t.history_only.clone())
            .filter(plain),
        account_id: skyelab_core::published_id::publish(&t.account_id, secret)
            .unwrap_or_else(|| "private".to_owned()),
        status: t.status,
        pinned: t.pinned_at.is_some(),
        preview,
        settled_at: t.settled_at,
        snoozed_until: t.snoozed_until,
        created_at: t.created_at,
        updated_at: t.updated_at,
        row: ThreadRow {
            cwd: t.cwd.to_string_lossy().into_owned(),
            permission_mode: t.permission_mode,
            agent_session_id: t.agent_session_id,
            worktree_path: path(t.worktree_path),
            worktree_branch: t.worktree_branch,
            branch: t.branch,
            worktree_base: t.worktree_base,
            pr_url: t.pr_url,
            pr_state: t.pr_state,
            parent_thread_id: t.parent_thread_id,
            pinned_at: t.pinned_at,
            archived_at: t.archived_at,
            unread: t.unread,
            forked_from: t.forked_from,
            side_of: t.side_of,
            compare_group: t.compare_group,
            scheduled_task_id: t.scheduled_task_id,
            limit_resume_at: t.limit_resume_at,
            history_only: t.history_only.filter(plain),
            delegated_from: from.map(|o| skyelab_protocol::DelegatedFrom {
                machine: o.origin_machine,
                parent_thread_id: o.parent_thread_id,
                parent_title: o.parent_title,
            }),
        },
    }
}

/// Changed rows as they read now: listed, or removed. A project listed again brings its threads back.
/// `None` when one can't be read: its change would be lost, so the caller restarts every stream.
pub(super) fn read_rows(
    store: &Store,
    rows: &[RowChange],
    accounts: &AccountsConfig,
    secret: Option<&str>,
) -> Option<Vec<ShellDelta>> {
    // A preview that can't be read fails the batch too: an update without it would blank the row's last reply.
    let thread = |t: skyelab_store::Thread| {
        let preview = store.last_reply(t.id, PREVIEW_CHARS)?;
        let from = store.delegated_from(t.id)?;
        anyhow::Ok(ShellDelta::ThreadUpdated(Box::new(wire_thread(
            t, preview, accounts, from, secret,
        ))))
    };
    let mut out = Vec::new();
    for row in rows {
        let read = match *row {
            RowChange::Project(id) => store.shell_project(id).and_then(|p| {
                let Some(p) = p else {
                    return Ok(vec![ShellDelta::ProjectRemoved { id }]);
                };
                let threads = store.list_threads(id)?;
                let mut deltas = vec![ShellDelta::ProjectUpdated(Box::new(wire_project(
                    p,
                    script_refs(store, id)?,
                    accounts,
                    secret,
                )))];
                for t in threads {
                    deltas.push(thread(t)?);
                }
                Ok(deltas)
            }),
            RowChange::Thread(id) => store.shell_thread(id).and_then(|t| match t {
                Some(t) => Ok(vec![thread(t)?]),
                None => Ok(vec![ShellDelta::ThreadRemoved { id }]),
            }),
        };
        match read {
            Ok(deltas) => out.extend(deltas),
            Err(e) => {
                eprintln!("skyelab-daemon: shell read failed, restarting the streams: {e:#}");
                return None;
            }
        }
    }
    Some(out)
}
