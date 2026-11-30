//! The Files tree without a window: which folders are listed and open, the rows they make, and the git marks mapped
//! onto the folder's own paths. Paths are `/`-separated and relative to the tree's folder (`""` is the folder).

use skyelab_core::files::{Entry, EntryKind, Listing};
use skyelab_git::{ChangeKind, Status};
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// A file's git state, as the tree marks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mark {
    Modified,
    Untracked,
    Added,
    Conflict,
}

impl Mark {
    /// The word screen readers hear after the name.
    pub fn word(self) -> &'static str {
        match self {
            Mark::Modified => "modified",
            Mark::Untracked => "untracked",
            Mark::Added => "added",
            Mark::Conflict => "conflict",
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Marks {
    files: HashMap<String, Mark>,
    /// Every folder above a marked file (never `""`).
    dirs: HashSet<String>,
}

impl Marks {
    /// Marks from `status`, whose paths are relative to `repo_root`, for the tree of `folder` (inside the repo). Both
    /// paths must be resolved the same way (canonical). A file with several states keeps the strongest
    /// (conflict, then added, untracked, modified); deleted files are not on disk, so they get none.
    pub fn from_status(status: &Status, repo_root: &Path, folder: &Path) -> Marks {
        let mut marks = Marks::default();
        let Ok(prefix) = folder.strip_prefix(repo_root) else {
            return marks;
        };
        let changes = status
            .staged
            .iter()
            .chain(&status.unstaged)
            .filter_map(|c| {
                let mark = match c.kind {
                    ChangeKind::Added => Mark::Added,
                    ChangeKind::Unmerged => Mark::Conflict,
                    ChangeKind::Deleted => return None,
                    _ => Mark::Modified,
                };
                Some((c.path.as_path(), mark))
            })
            .chain(
                status
                    .untracked
                    .iter()
                    .map(|p| (p.as_path(), Mark::Untracked)),
            );
        for (path, mark) in changes {
            let Ok(rel) = path.strip_prefix(prefix) else {
                continue;
            };
            let parts: Vec<String> = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect();
            if parts.is_empty() {
                continue;
            }
            for end in 1..parts.len() {
                marks.dirs.insert(parts[..end].join("/"));
            }
            let slot = marks.files.entry(parts.join("/")).or_insert(mark);
            *slot = (*slot).max(mark);
        }
        marks
    }

    pub fn file(&self, path: &str) -> Option<Mark> {
        self.files.get(path).copied()
    }

    pub fn dir_changed(&self, path: &str) -> bool {
        self.dirs.contains(path)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowKind {
    Dir {
        open: bool,
    },
    File,
    Link,
    /// The folder above holds more than it listed: this many are shown.
    More(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// For a `More` row, its folder's path.
    pub path: String,
    pub name: String,
    pub depth: usize,
    pub kind: RowKind,
}

/// The folders listed so far and the ones open. A folder is read only when it is on screen and open.
#[derive(Debug, Default)]
pub struct Tree {
    pub loaded: HashMap<String, Listing>,
    pub open: HashSet<String>,
}

pub fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_owned()
    } else {
        format!("{dir}/{name}")
    }
}

/// The folder holding `path` (`""` for a top-level entry).
pub fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

impl Tree {
    /// The folders on screen whose entries are shown: the root, then every open folder whose parents are open.
    pub fn shown_dirs(&self) -> Vec<String> {
        let mut out = vec![String::new()];
        out.extend(self.rows().into_iter().filter_map(|r| match r.kind {
            RowKind::Dir { open: true } => Some(r.path),
            _ => None,
        }));
        out
    }

    /// The shown folders not listed yet: what to read next.
    pub fn to_read(&self) -> Vec<String> {
        self.shown_dirs()
            .into_iter()
            .filter(|d| !self.loaded.contains_key(d))
            .collect()
    }

    pub fn rows(&self) -> Vec<Row> {
        let mut out = Vec::new();
        self.push_rows("", 0, &mut out);
        out
    }

    fn push_rows(&self, dir: &str, depth: usize, out: &mut Vec<Row>) {
        let Some(listing) = self.loaded.get(dir) else {
            return;
        };
        for e in &listing.entries {
            let path = join(dir, &e.name);
            let kind = match e.kind {
                EntryKind::Dir => RowKind::Dir {
                    open: self.open.contains(&path),
                },
                EntryKind::File => RowKind::File,
                EntryKind::Link => RowKind::Link,
            };
            let open = kind == RowKind::Dir { open: true };
            out.push(Row {
                path: path.clone(),
                name: e.name.clone(),
                depth,
                kind,
            });
            if open {
                self.push_rows(&path, depth + 1, out);
            }
        }
        if listing.truncated {
            out.push(Row {
                path: dir.to_owned(),
                name: String::new(),
                depth,
                kind: RowKind::More(listing.entries.len()),
            });
        }
    }
}

/// The first row from `start` on (wrapping around) whose name starts with `prefix`, ignoring case.
pub fn find(rows: &[Row], start: usize, prefix: &str) -> Option<usize> {
    let prefix = prefix.to_lowercase();
    (0..rows.len())
        .map(|i| (start + i) % rows.len())
        .find(|&i| {
            !matches!(rows[i].kind, RowKind::More(_))
                && rows[i].name.to_lowercase().starts_with(&prefix)
        })
}

/// The first `cap` of `files` (`/` paths) holding every whitespace-separated term of `query`, ignoring case, in their
/// order; `true` when more matched. Slow on a big list: call it off the UI thread.
pub fn filter_paths(files: &[String], query: &str, cap: usize) -> (Vec<String>, bool) {
    let terms: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    let mut hits = files.iter().filter(|f| {
        let f = f.to_lowercase();
        terms.iter().all(|t| f.contains(t.as_str()))
    });
    let out: Vec<String> = hits.by_ref().take(cap).cloned().collect();
    let more = hits.next().is_some();
    (out, more)
}

/// A tree holding only `matches` and the folders on their way, every folder open, each folder sorted as
/// `skyelab_core::files::list_dir` sorts (folders first, then by name ignoring case).
pub fn filtered(matches: &[(String, EntryKind)]) -> Tree {
    let mut tree = Tree::default();
    tree.loaded.insert(String::new(), Listing::default());
    let add = |tree: &mut Tree, dir: &str, name: &str, kind: EntryKind| {
        let listing = tree.loaded.entry(dir.to_owned()).or_default();
        if !listing.entries.iter().any(|e| e.name == name) {
            listing.entries.push(Entry {
                name: name.to_owned(),
                kind,
            });
        }
    };
    for (path, kind) in matches {
        let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
        let Some((last, dirs)) = parts.split_last() else {
            continue;
        };
        let mut dir = String::new();
        for d in dirs {
            add(&mut tree, &dir, d, EntryKind::Dir);
            dir = join(&dir, d);
            tree.open.insert(dir.clone());
            tree.loaded.entry(dir.clone()).or_default();
        }
        add(&mut tree, &dir, last, *kind);
        if *kind == EntryKind::Dir {
            let full = join(&dir, last);
            tree.loaded.entry(full.clone()).or_default();
            tree.open.insert(full);
        }
    }
    for listing in tree.loaded.values_mut() {
        listing.entries.sort_by(|a, b| {
            (a.kind != EntryKind::Dir)
                .cmp(&(b.kind != EntryKind::Dir))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                .then_with(|| a.name.cmp(&b.name))
        });
    }
    tree
}

/// The folders holding `path`, outermost first (`a/b/c` → `a`, `a/b`).
pub fn ancestors(path: &str) -> Vec<String> {
    let parts: Vec<&str> = path.split('/').collect();
    (1..parts.len()).map(|n| parts[..n].join("/")).collect()
}
