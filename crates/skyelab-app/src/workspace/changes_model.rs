//! What the Changes tab shows: every changed file in a folder's repo against `HEAD` (or a
//! worktree's base), flattened into fixed-height rows so a long diff renders through `uniform_list`.

use anyhow::{Context as _, Result};
use skyelab_git::{Against, ChangeKind, Line};
use std::collections::BTreeSet;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use super::thread_checkpoints::shared_claims::{self, Attribution};

#[path = "changes_wire.rs"]
pub(super) mod wire;

/// Untracked files come from the agent, so what is read of them for display is capped per file and in total.
const MAX_UNTRACKED_FILE: u64 = 1 << 20;
const MAX_UNTRACKED_TOTAL: u64 = 16 << 20;
/// git's hash of the empty tree: what a repo with no commits yet is compared against.
const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

#[derive(Debug, Clone, PartialEq)]
pub struct ChangedFile {
    pub path: PathBuf,
    /// Source of a rename or copy.
    pub old_path: Option<PathBuf>,
    pub kind: ChangeKind,
    pub binary: bool,
    /// Index of this file's header in [`Changes::rows`].
    pub first_row: usize,
}

pub use skyelab_agent::timeline::cards::LineKind;

#[derive(Debug, Clone, PartialEq)]
pub enum Row {
    /// Index into [`Changes::files`].
    File(usize),
    Hunk(String),
    Line {
        old: Option<u32>,
        new: Option<u32>,
        kind: LineKind,
        text: String,
    },
    /// No lines to show (binary, too large, a symlink).
    Placeholder(&'static str),
    /// A file with more diff lines than the caps allow; the count is in the row.
    TooLarge(usize),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Changes {
    pub files: Vec<ChangedFile>,
    pub rows: Vec<Row>,
    /// [`skyelab_git::snapshot_tree`] of the working tree, the same before and after the diff was read (else
    /// `None`): Commit refuses unless the tree still matches, so it never commits anything but what is shown.
    pub tree: Option<String>,
    /// How many of `files` have a change to commit. Against a worktree's base the diff also lists committed files.
    pub uncommitted: usize,
    /// The checkpoint key `checkpoints` and `bases` were read for: they belong to that thread only (#183).
    pub key: Option<String>,
    /// The thread's checkpoints when the tab loaded, by turn.
    pub checkpoints: Vec<skyelab_git::Checkpoint>,
    /// Its turn starts ([`skyelab_git::turn_bases`]), by turn.
    pub bases: Vec<skyelab_git::Checkpoint>,
    /// Working tree only: every path under the folder with a change to commit (a rename's old path too), and the
    /// untracked ones among them.
    pub pending: BTreeSet<PathBuf>,
    pub untracked: BTreeSet<PathBuf>,
    /// Working tree only: what changed since the thread's first checkpoint (`None` when that can't be read), and
    /// which of those are new since.
    pub thread_paths: Option<BTreeSet<PathBuf>>,
    pub thread_added: BTreeSet<PathBuf>,
    /// Another thread worked in the folder: what this read left out of the thread's diff, or may mix in.
    pub shared_note: Option<String>,
}

/// What the Changes tab compares: the working tree (against `HEAD` or the worktree base), or a thread's
/// checkpoints.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Scope {
    #[default]
    Working,
    /// Checkpoint 0 against the working tree now.
    SinceStart,
    /// Checkpoint `n - 1` against checkpoint `n`.
    Turn(u32),
}

/// [`load`] for `Scope::Working`, else the checkpoint diff it names. `checkpoints` (the thread's, by turn) are
/// listed on the result either way so the tab can offer the turns.
pub fn load_scope(
    dir: &Path,
    base: Option<&str>,
    scope: Scope,
    key: Option<&str>,
    ignore_ws: bool,
    who: Option<&Attribution>,
) -> Result<Changes> {
    let (checkpoints, bases) = match key {
        Some(key) => (
            skyelab_git::checkpoints(dir, key).unwrap_or_default(),
            skyelab_git::turn_bases(dir, key).unwrap_or_default(),
        ),
        None => Default::default(),
    };
    let tree_of = |turn: u32| {
        checkpoints
            .iter()
            .find(|c| c.turn == turn)
            .map(|c| c.tree.clone())
            .with_context(|| format!("there is no checkpoint for turn {turn} any more"))
    };
    // What the thread may claim when another thread worked in the folder (`shared_claims`).
    let claim = match (key, who) {
        (Some(key), Some(who)) => shared_claims::claim(dir, key, scope, &checkpoints, who),
        _ => None,
    };
    let narrow = |diffs| match &claim {
        Some(s) => shared_claims::keep(diffs, s),
        None => (diffs, None),
    };
    let mut changes = match scope {
        Scope::Working => {
            let mut c = load_with(dir, base, ignore_ws)?;
            if let (Ok(from), Some(now)) = (tree_of(0), &c.tree)
                && let Ok(changes) = skyelab_git::tree_changes(dir, &from, now)
            {
                c.thread_added = (changes.iter().filter(|(_, added)| *added))
                    .map(|(p, _)| p.clone())
                    .collect();
                c.thread_paths = Some(changes.into_iter().map(|(p, _)| p).collect());
            }
            if let (Some(s), Some(paths)) = (&claim, &mut c.thread_paths) {
                shared_claims::keep_ticks(paths, s);
                shared_claims::keep_ticks(&mut c.thread_added, s);
            }
            c
        }
        Scope::SinceStart => {
            let now = skyelab_git::snapshot_tree(dir)?;
            let from = tree_of(0)?;
            let (diffs, note) = narrow(diff_ws(dir, Against::Trees(&from, &now), ignore_ws)?);
            Changes {
                shared_note: note,
                ..from_diffs(diffs)
            }
        }
        Scope::Turn(n) => {
            let from = turn_start(&checkpoints, &bases, n)
                .map(|c| c.tree.clone())
                .with_context(|| format!("there is no checkpoint for turn {n} any more"))?;
            let to = tree_of(n)?;
            let (diffs, note) = narrow(diff_ws(dir, Against::Trees(&from, &to), ignore_ws)?);
            Changes {
                shared_note: note,
                ..from_diffs(diffs)
            }
        }
    };
    changes.key = key.map(str::to_owned);
    changes.checkpoints = checkpoints;
    changes.bases = bases;
    Ok(changes)
}

/// Rows for checkpoint diffs: both sides are trees, so there is nothing untracked to add.
pub(super) fn from_diffs(diffs: Vec<skyelab_git::FileDiff>) -> Changes {
    let mut lines_left = skyelab_git::MAX_TOTAL_LINES;
    let mut entries = diff_entries(diffs, &mut lines_left);
    entries.sort_by(|a, b| super::changes_tree::tree_order(&a.0.path, &b.0.path));
    assemble(entries, None)
}

/// The tree turn `n` started from: its `base-<n>`, else checkpoint `n - 1` (an older build's, or a turn queued
/// behind the one before).
pub fn turn_start<'a>(
    checkpoints: &'a [skyelab_git::Checkpoint],
    bases: &'a [skyelab_git::Checkpoint],
    n: u32,
) -> Option<&'a skyelab_git::Checkpoint> {
    (bases.iter().find(|b| b.turn == n)).or_else(|| checkpoints.iter().find(|c| c.turn + 1 == n))
}

/// The turns a thread has (turn `n` needs checkpoints `n - 1` and `n`).
pub fn turns(checkpoints: &[skyelab_git::Checkpoint]) -> Vec<u32> {
    checkpoints
        .iter()
        .map(|c| c.turn)
        .filter(|t| *t > 0 && checkpoints.iter().any(|c| c.turn == t - 1))
        .collect()
}

/// The rewind confirm: every file it changes, by what happens to it, and the ignored files it leaves unless asked.
pub fn rewind_message(plan: &skyelab_git::RewindPlan, overwrite_ignored: bool) -> String {
    fn list(paths: &[PathBuf]) -> String {
        let mut sorted: Vec<String> = paths.iter().map(|p| p.display().to_string()).collect();
        sorted.sort();
        sorted.join(", ")
    }
    if plan.is_empty() {
        return "Nothing to rewind: the files already match.".into();
    }
    let mut parts = Vec::new();
    if !plan.restore.is_empty() {
        parts.push(format!("Restores {}", list(&plan.restore)));
    }
    if !plan.remove.is_empty() {
        parts.push(format!("Deletes {}", list(&plan.remove)));
    }
    if !plan.ignored.is_empty() {
        let verb = if overwrite_ignored {
            "Overwrites ignored"
        } else {
            "Leaves ignored"
        };
        parts.push(format!("{verb} {}", list(&plan.ignored)));
    }
    parts.join(". ") + "."
}

/// Tracked changes from `diff HEAD` (staged and unstaged together), untracked files from `status`.
/// With a `base` commit, tracked changes are since that commit, commits included.
#[cfg(test)]
pub fn load(dir: &Path, base: Option<&str>) -> Result<Changes> {
    load_with(dir, base, false)
}

/// [`load`], with whitespace-only changes hidden when `ignore_ws`.
fn load_with(dir: &Path, base: Option<&str>, ignore_ws: bool) -> Result<Changes> {
    let root = skyelab_git::repo_root(dir)?;
    // Before and after the diff: if they differ, what's shown may be neither, so Commit refuses (`tree: None`).
    // A failed snapshot (say an unreadable file) still shows the tab, and Commit refuses the same way.
    let tree = skyelab_git::snapshot_tree(&root).ok();
    // What is left of the diff's line cap for untracked files, after the tracked ones.
    let mut lines_left = skyelab_git::MAX_TOTAL_LINES;
    let diffs = match base {
        Some(base) => diff_ws(dir, Against::MergeBase(base), ignore_ws)?,
        None => diff_head(dir, ignore_ws)?,
    };
    let mut entries = diff_entries(diffs, &mut lines_left);
    let mut budget = MAX_UNTRACKED_TOTAL;
    let status = skyelab_git::status(dir)?;
    // What Commit can take: every change under the project folder (a folder inside a bigger repo commits only
    // itself), even one the base diff doesn't list (a committed file deleted again). git's root is a real path.
    let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_owned());
    let folder = (real(dir).strip_prefix(real(&root)).map(Path::to_owned)).unwrap_or_default();
    let inside = |p: &&Path| p.starts_with(&folder);
    let uncommitted = status.changed_paths().into_iter().filter(inside).count();
    let renamed = status.staged.iter().chain(&status.unstaged);
    let pending: BTreeSet<PathBuf> = (status.changed_paths().into_iter())
        .chain(renamed.filter_map(|f| f.orig_path.as_deref()))
        .filter(inside)
        .map(Path::to_owned)
        .collect();
    let untracked = (status.untracked.iter().map(PathBuf::as_path))
        .filter(inside)
        .map(Path::to_owned)
        .collect();
    for rel in status.untracked.clone() {
        let max_lines = skyelab_git::MAX_FILE_LINES.min(lines_left);
        let (binary, rows) = untracked_rows(&root.join(&rel), &mut budget, max_lines);
        let shown = rows
            .iter()
            .filter(|r| matches!(r, Row::Line { .. }))
            .count();
        lines_left -= shown;
        entries.push((file(rel, None, ChangeKind::Added, binary), rows));
    }
    entries.sort_by(|a, b| super::changes_tree::tree_order(&a.0.path, &b.0.path));

    let after = skyelab_git::snapshot_tree(&root).ok();
    let mut changes = assemble(entries, tree.filter(|t| after.as_ref() == Some(t)));
    (changes.uncommitted, changes.pending, changes.untracked) = (uncommitted, pending, untracked);
    Ok(changes)
}

fn assemble(entries: Vec<(ChangedFile, Vec<Row>)>, tree: Option<String>) -> Changes {
    let mut changes = Changes {
        tree,
        ..Changes::default()
    };
    for (mut f, rows) in entries {
        f.first_row = changes.rows.len();
        changes.rows.push(Row::File(changes.files.len()));
        changes.rows.extend(rows);
        changes.files.push(f);
    }
    changes
}

/// Each diffed file with its rows, `lines_left` counting down the total cap.
fn diff_entries(
    diffs: Vec<skyelab_git::FileDiff>,
    lines_left: &mut usize,
) -> Vec<(ChangedFile, Vec<Row>)> {
    let mut entries = Vec::new();
    for d in diffs {
        let Some(path) = d.new_path.clone().or(d.old_path.clone()) else {
            continue;
        };
        let mut rows = Vec::new();
        if d.binary {
            rows.push(Row::Placeholder("Binary file"));
        }
        if let Some(n) = d.too_large {
            rows.push(Row::TooLarge(n));
        }
        if rows.is_empty() && d.hunks.is_empty() && d.kind == ChangeKind::Modified {
            rows.push(Row::Placeholder(
                "No lines to show: only whitespace or the file mode changed",
            ));
        }
        for h in &d.hunks {
            *lines_left = lines_left.saturating_sub(h.lines.len());
            rows.push(Row::Hunk(format!(
                "@@ -{},{} +{},{} @@ {}",
                h.old_start, h.old_lines, h.new_start, h.new_lines, h.header
            )));
            let (mut old, mut new) = (h.old_start, h.new_start);
            for line in &h.lines {
                rows.push(match line {
                    Line::Context(t) => {
                        let row = line_row(Some(old), Some(new), LineKind::Context, t);
                        (old, new) = (old + 1, new + 1);
                        row
                    }
                    Line::Removed(t) => {
                        old += 1;
                        line_row(Some(old - 1), None, LineKind::Removed, t)
                    }
                    Line::Added(t) => {
                        new += 1;
                        line_row(None, Some(new - 1), LineKind::Added, t)
                    }
                });
            }
        }
        let old_path = matches!(d.kind, ChangeKind::Renamed | ChangeKind::Copied)
            .then(|| d.old_path.clone())
            .flatten();
        entries.push((file(path, old_path, d.kind, d.binary), rows));
    }
    entries
}

/// [`skyelab_git::diff_with`], except that hiding whitespace never hides a file: `git diff -w` drops a file whose
/// only change is whitespace, but Commit still takes it, so it stays listed with no lines.
fn diff_ws(
    dir: &Path,
    against: Against,
    ignore_ws: bool,
) -> std::result::Result<Vec<skyelab_git::FileDiff>, skyelab_git::Error> {
    let all = skyelab_git::diff_with(dir, against, false)?;
    if !ignore_ws {
        return Ok(all);
    }
    let quiet = skyelab_git::diff_with(dir, against, true)?;
    Ok(all
        .into_iter()
        .map(|f| {
            let same = |q: &&skyelab_git::FileDiff| {
                (&q.old_path, &q.new_path) == (&f.old_path, &f.new_path)
            };
            match quiet.iter().find(same) {
                Some(q) => q.clone(),
                None => skyelab_git::FileDiff {
                    hunks: Vec::new(),
                    too_large: None,
                    ..f
                },
            }
        })
        .collect())
}

/// `diff HEAD`, or against the empty tree while the repo has no commit to compare with.
fn diff_head(dir: &Path, ignore_ws: bool) -> Result<Vec<skyelab_git::FileDiff>> {
    match diff_ws(dir, Against::Rev("HEAD"), ignore_ws) {
        Err(skyelab_git::Error::Git { stderr, .. })
            if stderr.contains("bad revision") || stderr.contains("unknown revision") =>
        {
            Ok(diff_ws(dir, Against::Rev(EMPTY_TREE), ignore_ws)?)
        }
        other => Ok(other?),
    }
}

fn file(path: PathBuf, old_path: Option<PathBuf>, kind: ChangeKind, binary: bool) -> ChangedFile {
    ChangedFile {
        path,
        old_path,
        kind,
        binary,
        first_row: 0,
    }
}

/// Longest diff line shown. A row never wraps and is clipped by the pane anyway, but shaping a minified
/// megabyte-long line on every frame would stall scrolling.
const MAX_LINE_CHARS: usize = 2_000;

fn line_row(old: Option<u32>, new: Option<u32>, kind: LineKind, text: &str) -> Row {
    let text = match text.char_indices().nth(MAX_LINE_CHARS) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.to_owned(),
    };
    Row::Line {
        old,
        new,
        kind,
        text,
    }
}

/// An untracked file shown as all added lines. Never follows a link: it could point at any file
/// on disk, another account's credentials included.
fn untracked_rows(path: &Path, budget: &mut u64, max_lines: usize) -> (bool, Vec<Row>) {
    let placeholder = |p| (false, vec![Row::Placeholder(p)]);
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return placeholder("Can't read this file");
    };
    if !meta.is_file() {
        return placeholder("Not a regular file");
    }
    if meta.len() > MAX_UNTRACKED_FILE {
        return placeholder("File too large to show");
    }
    if meta.len() > *budget {
        return placeholder("Not shown: too many new files");
    }
    let mut bytes = Vec::new();
    // shortcut: a FIFO swapped in after the lstat blocks this open; open with O_NONBLOCK if that shows up.
    let read = std::fs::File::open(path).and_then(|f| {
        if !same_file(&meta, &f.metadata()?) {
            return Err(std::io::Error::other("the file changed while it was read"));
        }
        f.take(MAX_UNTRACKED_FILE).read_to_end(&mut bytes)
    });
    if read.is_err() {
        return placeholder("Can't read this file");
    }
    *budget = budget.saturating_sub(bytes.len() as u64);
    // The same probe git uses: a NUL in the first 8000 bytes means binary.
    if bytes.iter().take(8000).any(|b| *b == 0) {
        return (true, vec![Row::Placeholder("Binary file")]);
    }
    let text = String::from_utf8_lossy(&bytes);
    let n = text.lines().count();
    if n > max_lines {
        return (false, vec![Row::TooLarge(n)]);
    }
    let rows = text
        .lines()
        .enumerate()
        .map(|(i, l)| line_row(None, Some(i as u32 + 1), LineKind::Added, l))
        .collect();
    (false, rows)
}

/// The file opened is the one checked with lstat, not a link swapped in between.
#[cfg(unix)]
fn same_file(checked: &std::fs::Metadata, opened: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt as _;
    opened.is_file() && (checked.dev(), checked.ino()) == (opened.dev(), opened.ino())
}

#[cfg(not(unix))]
fn same_file(_: &std::fs::Metadata, opened: &std::fs::Metadata) -> bool {
    opened.is_file()
}
