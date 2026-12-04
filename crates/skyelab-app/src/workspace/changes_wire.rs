//! The Changes tab's model on the wire (protocol 1.12): the serving machine sends what its own tab would show, and
//! the other machine shows it with the same rows.

use super::{ChangedFile, Changes, LineKind, Row};
use skyelab_git::ChangeKind;
use skyelab_protocol as wire;
use std::path::{Path, PathBuf};

/// The path as git names it. `\\` is a separator only on Windows; elsewhere it is part of a name, and turning it into
/// `/` would make the serving machine check a different path than the one diffed.
fn text(p: &Path) -> String {
    let s = p.to_string_lossy();
    match cfg!(windows) {
        true => s.replace('\\', "/"),
        false => s.into_owned(),
    }
}

fn status(k: ChangeKind) -> wire::FileStatus {
    match k {
        ChangeKind::Added => wire::FileStatus::Added,
        ChangeKind::Modified => wire::FileStatus::Modified,
        ChangeKind::Deleted => wire::FileStatus::Deleted,
        ChangeKind::Renamed => wire::FileStatus::Renamed,
        ChangeKind::Copied => wire::FileStatus::Copied,
        ChangeKind::TypeChanged => wire::FileStatus::TypeChanged,
        ChangeKind::Unmerged => wire::FileStatus::Unmerged,
    }
}

fn kind(s: wire::FileStatus) -> ChangeKind {
    match s {
        wire::FileStatus::Added => ChangeKind::Added,
        wire::FileStatus::Modified => ChangeKind::Modified,
        wire::FileStatus::Deleted => ChangeKind::Deleted,
        wire::FileStatus::Renamed => ChangeKind::Renamed,
        wire::FileStatus::Copied => ChangeKind::Copied,
        wire::FileStatus::TypeChanged => ChangeKind::TypeChanged,
        wire::FileStatus::Unmerged => ChangeKind::Unmerged,
    }
}

/// The notes a row may carry here (`Row::Placeholder` holds static text); another note reads as the first.
const NOTES: [&str; 7] = [
    "No lines to show",
    "Binary file",
    "No lines to show: only whitespace or the file mode changed",
    "Can't read this file",
    "Not a regular file",
    "File too large to show",
    "Not shown: too many new files",
];

/// What this machine's tab shows, for another machine, at most [`wire::MAX_DIFF_BYTES`] of diff text. `only`: one
/// file's header and rows (a `file_diff`).
pub(in crate::workspace) fn to_wire(c: &Changes, only: Option<&Path>) -> wire::WireChanges {
    let keep = |f: &ChangedFile| only.is_none_or(|p| f.path == p);
    let mut index = std::collections::HashMap::new();
    let files: Vec<wire::ChangedFile> = (c.files.iter().enumerate())
        .filter(|(_, f)| keep(f))
        .map(|(i, f)| {
            index.insert(i, index.len());
            wire::ChangedFile {
                path: text(&f.path),
                old_path: f.old_path.as_deref().map(text),
                status: status(f.kind),
                binary: f.binary,
            }
        })
        .collect();
    let mut rows = Vec::new();
    let mut on = false;
    for row in &c.rows {
        if let Row::File(i) = row {
            on = index.contains_key(i);
        }
        if !on {
            continue;
        }
        rows.push(match row {
            Row::File(i) => wire::DiffRow::File { file: index[i] },
            Row::Hunk(h) => wire::DiffRow::Hunk { header: h.clone() },
            Row::Line {
                old,
                new,
                kind,
                text,
            } => wire::DiffRow::Line {
                old: *old,
                new: *new,
                kind: match kind {
                    LineKind::Context => wire::LineKind::Context,
                    LineKind::Added => wire::LineKind::Added,
                    LineKind::Removed => wire::LineKind::Removed,
                },
                text: text.clone(),
            },
            Row::Placeholder(t) => wire::DiffRow::Note {
                text: (*t).to_owned(),
            },
            Row::TooLarge(n) => wire::DiffRow::TooLarge { lines: *n },
        });
    }
    let texts = |s: &std::collections::BTreeSet<PathBuf>| s.iter().map(|p| text(p)).collect();
    wire::WireChanges {
        files,
        rows,
        tree: c.tree.clone(),
        uncommitted: c.uncommitted,
        pending: texts(&c.pending),
        untracked: texts(&c.untracked),
        thread_paths: c.thread_paths.as_ref().map(texts),
    }
    .bounded()
}

/// Another machine's changes as this tab's model. The diff text is that machine's: it is only drawn as text.
pub(in crate::workspace) fn from_wire(w: wire::WireChanges) -> Changes {
    let mut files: Vec<ChangedFile> = (w.files.into_iter())
        .map(|f| ChangedFile {
            path: PathBuf::from(f.path),
            old_path: f.old_path.map(PathBuf::from),
            kind: kind(f.status),
            binary: f.binary,
            first_row: 0,
        })
        .collect();
    let rows: Vec<Row> = (w.rows.into_iter())
        .filter(|r| !matches!(r, wire::DiffRow::File { file } if *file >= files.len()))
        .map(|r| match r {
            wire::DiffRow::File { file } => Row::File(file),
            wire::DiffRow::Hunk { header } => Row::Hunk(header),
            wire::DiffRow::Line {
                old,
                new,
                kind,
                text,
            } => Row::Line {
                old,
                new,
                kind: match kind {
                    wire::LineKind::Context => LineKind::Context,
                    wire::LineKind::Added => LineKind::Added,
                    wire::LineKind::Removed => LineKind::Removed,
                },
                text,
            },
            wire::DiffRow::Note { text } => {
                Row::Placeholder(NOTES.into_iter().find(|n| *n == text).unwrap_or(NOTES[0]))
            }
            wire::DiffRow::TooLarge { lines } => Row::TooLarge(lines),
        })
        .collect();
    for (i, row) in rows.iter().enumerate() {
        if let Row::File(f) = row {
            files[*f].first_row = i;
        }
    }
    let paths = |v: Vec<String>| v.into_iter().map(PathBuf::from).collect();
    Changes {
        files,
        rows,
        tree: w.tree,
        uncommitted: w.uncommitted,
        pending: paths(w.pending),
        untracked: paths(w.untracked),
        thread_paths: w.thread_paths.map(paths),
        ..Changes::default()
    }
}
