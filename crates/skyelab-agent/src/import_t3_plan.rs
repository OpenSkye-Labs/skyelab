//! What an import of T3's data does: each folder's account, each thread resumable or read-only.

use super::super::{Entry, Timeline, claude_dir_name, codex, valid_id};
use super::{Snapshot, Thread, driver};
use crate::{Block, Event};
use skyelab_core::{Account, AccountsConfig, Binding, Provider};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// What becomes of one thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThreadPlan {
    /// Continues in SkyeLab under the folder's account: the session lives in that account's dir.
    Resumable { session: String },
    /// History only, labelled with the account it ran under; it can never be continued.
    ReadOnly { ran_under: String },
}

/// What becomes of one project, in the order of [`Snapshot::projects`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectPlan {
    pub root: PathBuf,
    /// The account whose config dir ran most of its threads; `None` when none did, or two tie.
    pub suggested: Option<String>,
    /// The account it will be bound to: its binding, else the user's pick, else the suggestion.
    pub account: Option<String>,
    /// Already bound (here or by a parent folder): the import can't change it.
    pub locked: bool,
    /// In the order of [`Project::threads`].
    pub threads: Vec<ThreadPlan>,
}

impl ProjectPlan {
    pub fn read_only(&self) -> usize {
        self.threads
            .iter()
            .filter(|t| matches!(t, ThreadPlan::ReadOnly { .. }))
            .count()
    }
}

/// A folder as the OS resolves it, so two spellings of one folder (a link, `..`) compare equal; a path that can't be
/// resolved is only normalized, the same way on both sides.
fn real(p: &Path) -> PathBuf {
    p.canonicalize().map_or_else(
        |_| p.components().collect(),
        |r| skyelab_core::files::without_verbatim(&r),
    )
}

/// The instance's provider and config dir: settings.json's, else the built-in instance's (its id is its driver)
/// with the provider's default dir.
fn instance_dir(snap: &Snapshot, id: &str, home: &Path) -> Option<(Provider, PathBuf)> {
    let entry = snap.instances.iter().find(|i| i.id == id);
    let provider = entry.map_or_else(|| driver(id), |i| i.provider)?;
    let dir = entry
        .and_then(|i| i.home.clone())
        .or_else(|| match provider {
            Provider::Claude => Some(home.join(".claude")),
            Provider::Codex => Some(home.join(".codex")),
            Provider::Cursor | Provider::Antigravity => None,
        })?;
    Some((provider, real(&dir)))
}

/// The SkyeLab account that is this instance: same provider, same real config dir.
fn account_of<'a>(
    dirs: &HashMap<PathBuf, Vec<&'a Account>>,
    instance: Option<(Provider, PathBuf)>,
) -> Option<&'a Account> {
    let (provider, dir) = instance?;
    dirs.get(&dir)?
        .iter()
        .find(|a| a.provider == provider)
        .copied()
}

/// Decides each folder's account and each thread's fate. Reads the disk (session files, real paths): run it off the UI
/// thread. `picks` are the user's account choices by folder; a folder that is already bound ignores them.
pub fn plan(
    snap: &Snapshot,
    config: &AccountsConfig,
    home: &Path,
    picks: &HashMap<PathBuf, String>,
) -> Vec<ProjectPlan> {
    let mut dirs: HashMap<PathBuf, Vec<&Account>> = HashMap::new();
    for a in &config.accounts {
        dirs.entry(real(&a.config_dir)).or_default().push(a);
    }
    let mut rollouts: HashMap<PathBuf, Vec<String>> = HashMap::new();
    snap.projects
        .iter()
        .map(|p| {
            let ran: Vec<Option<&Account>> = p
                .threads
                .iter()
                .map(|t| {
                    let inst = t
                        .instance
                        .as_deref()
                        .filter(|_| !t.legacy)
                        .and_then(|i| instance_dir(snap, i, home));
                    account_of(&dirs, inst)
                })
                .collect();
            let suggested = suggest(&ran);
            let bound = config.resolve(&p.root);
            let (account, locked) = match bound {
                Some(a) => (Some(a.id.clone()), true),
                None => (
                    picks
                        .get(&p.root)
                        .filter(|id| config.accounts.iter().any(|a| &a.id == *id))
                        .cloned()
                        .or_else(|| suggested.clone()),
                    false,
                ),
            };
            // The bindings as they will be once this folder is bound, so a worktree is checked as the send will be.
            let mut after = config.clone();
            if let (Some(id), false) = (&account, locked) {
                let _ = after.add_binding(Binding::new(p.root.clone(), id.clone()));
            }
            let target = account
                .as_ref()
                .and_then(|id| config.accounts.iter().find(|a| &a.id == id));
            let threads = p
                .threads
                .iter()
                .zip(&ran)
                .map(|(t, ran)| {
                    let label = match (ran, &t.instance) {
                        // Its own account, but nothing to continue (no session, or its file is gone).
                        (Some(a), _) if target.is_some_and(|t| t.id == a.id) => {
                            format!("{} with no session left to continue", a.label)
                        }
                        (Some(a), _) => a.label.clone(),
                        _ if t.legacy => "an earlier T3 Code version".to_owned(),
                        (None, Some(i)) => format!("T3 instance {i}"),
                        (None, None) => "an unknown T3 account".to_owned(),
                    };
                    let read_only = ThreadPlan::ReadOnly { ran_under: label };
                    let (Some(target), Some(ran), Some(id)) = (target, ran, &t.native_id) else {
                        return read_only;
                    };
                    let resumable = ran.id == target.id
                        && valid_id(id)
                        && id.len() <= 128
                        && after.resolve(&t.cwd).is_some_and(|a| a.id == target.id)
                        && session_exists(target, &t.cwd, id, &mut rollouts);
                    if resumable {
                        ThreadPlan::Resumable {
                            session: id.clone(),
                        }
                    } else {
                        read_only
                    }
                })
                .collect();
            ProjectPlan {
                root: p.root.clone(),
                suggested,
                account,
                locked,
                threads,
            }
        })
        .collect()
}

/// The account most threads ran on; `None` on a tie or when none matched.
fn suggest(ran: &[Option<&Account>]) -> Option<String> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for a in ran.iter().flatten() {
        *counts.entry(a.id.as_str()).or_default() += 1;
    }
    let max = *counts.values().max()?;
    let mut top = counts.iter().filter(|(_, n)| **n == max);
    let first = top.next()?;
    top.next().is_none().then(|| (*first.0).to_owned())
}

/// The session's own file is in `account`'s dir: Claude's `projects/<cwd key>/<id>.jsonl`, Codex's rollout.
fn session_exists(
    account: &Account,
    cwd: &Path,
    id: &str,
    rollouts: &mut HashMap<PathBuf, Vec<String>>,
) -> bool {
    match account.provider {
        Provider::Claude => account
            .config_dir
            .join("projects")
            .join(claude_dir_name(&real(cwd)))
            .join(format!("{id}.jsonl"))
            .is_file(),
        Provider::Codex => {
            let names = rollouts
                .entry(account.config_dir.clone())
                .or_insert_with(|| {
                    codex::all_files(&account.config_dir)
                        .iter()
                        .filter_map(|p| Some(p.file_name()?.to_string_lossy().into_owned()))
                        .collect()
                });
            let tail = format!("-{id}.jsonl");
            names.iter().any(|n| n.ends_with(&tail))
        }
        Provider::Cursor | Provider::Antigravity => false,
    }
}

/// The thread's history as the session import gives it: prompts and assistant text, each turn closed with a result,
/// with each entry's time.
pub fn entries(thread: &Thread) -> Vec<(Entry, i64)> {
    let mut tl = Timeline::default();
    for m in &thread.messages {
        tl.at(m.at_ms);
        let mut text = m.text.clone();
        if m.attachments > 0 {
            let note = match m.attachments {
                1 => "(1 attachment not imported)".to_owned(),
                n => format!("({n} attachments not imported)"),
            };
            text = if text.is_empty() {
                note
            } else {
                format!("{text}\n\n{note}")
            };
        }
        if m.user {
            tl.prompt(text);
        } else {
            tl.agent(Event::Assistant {
                content: vec![Block::Text { text }],
            });
        }
    }
    tl.end_turn();
    tl.entries.into_iter().zip(tl.times).collect()
}
