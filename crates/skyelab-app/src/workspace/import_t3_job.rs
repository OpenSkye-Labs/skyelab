//! Writing a confirmed T3 Code import into the store: off the UI thread, in batches, cancellable between batches.
//! Each thread is planned again against the bindings as saved, so it can be continued only on the account its folder
//! is bound to now; every other thread is written as history only.

use super::super::thread_model::Record;
use super::super::{SharedStore, lock};
use anyhow::Result;
use skyelab_agent::import::Entry;
use skyelab_agent::import::t3::{self, Snapshot, ThreadPlan};
use skyelab_core::AccountsConfig;
use skyelab_store::{NewThread, T3Thread};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// Threads written per store transaction: the UI's own store use waits at most one batch.
pub(in crate::workspace) const BATCH: usize = 200;

/// What an import did, for the notice.
#[derive(Debug, Default, PartialEq, Eq)]
pub(in crate::workspace) struct Outcome {
    pub projects: usize,
    /// Threads written that can be continued.
    pub resumable: usize,
    /// Threads written as history only.
    pub read_only: usize,
    /// Threads SkyeLab already had: an earlier import, or the same session imported or started here.
    pub already: usize,
    /// The user cancelled: the batches written so far stay.
    pub cancelled: bool,
}

/// One confirmed row: the T3 project, its folder, and the account the folder is bound to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::workspace) struct Choice {
    pub project: String,
    pub dir: PathBuf,
    pub account: String,
    /// It was already bound when previewed.
    pub locked: bool,
}

/// Writes the threads of each project in `accepted` (its folder already bound to its account in `config`).
/// `progress(done, total)` follows every batch. Stops between batches once `cancel` is set.
pub(in crate::workspace) fn write(
    store: &SharedStore,
    snap: &Snapshot,
    config: &AccountsConfig,
    home: &Path,
    accepted: &[Choice],
    cancel: &AtomicBool,
    progress: &dyn Fn(usize, usize),
) -> Result<Outcome> {
    let picks: HashMap<PathBuf, String> = accepted
        .iter()
        .map(|c| (c.dir.clone(), c.account.clone()))
        .collect();
    let plans = t3::plan(snap, config, home, &picks, &[]);
    let mut out = Outcome::default();
    let chosen: Vec<_> = snap
        .projects
        .iter()
        .zip(&plans)
        // Only the projects confirmed (two T3 projects can share a folder), on the account confirmed, as saved.
        .filter(|(p, plan)| {
            accepted.iter().any(|c| {
                c.project == p.id && c.dir == p.root && plan.account.as_ref() == Some(&c.account)
            })
        })
        .collect();
    let total: usize = chosen.iter().map(|(p, _)| p.threads.len()).sum();
    let mut done = 0;
    progress(0, total);
    for (project, plan) in chosen {
        if cancel.load(Ordering::Relaxed) {
            out.cancelled = true;
            return Ok(out);
        }
        let Some(account) = &plan.account else {
            continue;
        };
        let scripts: Vec<(&str, &str, bool)> = project
            .scripts
            .iter()
            .map(|s| (s.name.as_str(), s.command.as_str(), s.setup))
            .collect();
        let name = if project.title.trim().is_empty() {
            project.root.file_name().map_or_else(
                || project.root.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            )
        } else {
            project.title.clone()
        };
        let name = skyelab_core::hidden_text::reveal(&name).into_owned(); // T3's title, drawn as a project name (#129)
        let stored = lock(store)?.import_t3_project(&name, &project.root, &scripts)?;
        out.projects += 1;
        let pairs: Vec<_> = project.threads.iter().zip(&plan.threads).collect();
        for batch in pairs.chunks(BATCH) {
            if cancel.load(Ordering::Relaxed) {
                out.cancelled = true;
                return Ok(out);
            }
            let rows: Vec<_> = batch
                .iter()
                .map(|(t, how)| {
                    let events: Vec<(&'static str, String, i64)> = t3::entries(t)
                        .into_iter()
                        .map(|(e, at)| {
                            let (kind, payload) = match e {
                                Entry::Prompt(p) => Record::Prompt(p),
                                Entry::Agent(e) => Record::Agent(e),
                            }
                            .to_row();
                            (kind, payload, if at > 0 { at } else { t.updated_ms })
                        })
                        .collect();
                    let (session, history, account_id) = match how {
                        ThreadPlan::Resumable { session } => {
                            (Some(session.clone()), None, account.clone())
                        }
                        // Never a real account's id: a history-only row must resolve to no account.
                        ThreadPlan::ReadOnly { ran_under } => (
                            None,
                            Some(ran_under.clone()),
                            format!("t3:{}", t.instance.as_deref().unwrap_or("legacy")),
                        ),
                    };
                    (t, events, session, history, account_id)
                })
                .collect();
            let threads: Vec<T3Thread> = rows
                .iter()
                .map(|(t, events, session, history, account_id)| T3Thread {
                    new: NewThread {
                        project_id: stored.id,
                        title: if t.title.trim().is_empty() {
                            "Imported thread"
                        } else {
                            &t.title
                        },
                        cwd: &t.cwd,
                        account_id,
                        status: "stopped",
                    },
                    t3_id: &t.id,
                    session: session.as_deref(),
                    history_only: history.as_deref(),
                    archived_at: t.archived.then_some(t.updated_ms),
                    created_at: (t.created_ms > 0).then_some(t.created_ms),
                    updated_at: t.updated_ms,
                    events,
                })
                .collect();
            for (made, t) in lock(store)?
                .import_t3_threads(&threads)?
                .iter()
                .zip(&threads)
            {
                match made {
                    None => out.already += 1,
                    Some(_) if t.session.is_some() => out.resumable += 1,
                    Some(_) => out.read_only += 1,
                }
            }
            done += batch.len();
            progress(done, total);
        }
    }
    Ok(out)
}

/// The notice after an import.
pub(in crate::workspace) fn summary(o: &Outcome, refused: &[(PathBuf, String)]) -> String {
    let plural = |n: usize, one: &str, many: &str| {
        if n == 1 {
            format!("1 {one}")
        } else {
            format!("{n} {many}")
        }
    };
    let mut text = format!(
        "{}Imported {} from T3 Code: {} to continue, {} as history only.",
        if o.cancelled { "Cancelled. " } else { "" },
        plural(o.projects, "project", "projects"),
        plural(o.resumable, "thread", "threads"),
        o.read_only
    );
    if o.already > 0 {
        text += &format!(" {} were already here.", o.already);
    }
    for (dir, why) in refused {
        let name = dir.file_name().map_or_else(
            || dir.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        let name = skyelab_core::hidden_text::reveal(&name);
        text += &format!(" {name} was left out: {why}.");
    }
    text
}
