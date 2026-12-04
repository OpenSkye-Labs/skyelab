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

    /// Marks from another machine's `status` (1.14), already named from the tree's folder there. It can't tell an
    /// untracked file from an added one, so both read as added.
    pub fn from_remote(files: &[skyelab_protocol::ChangedFile]) -> Marks {
        use skyelab_protocol::FileStatus as S;
        let mut marks = Marks::default();
        for f in files {
            let mark = match f.status {
                S::Deleted => continue,
                S::Added => Mark::Added,
                S::Unmerged => Mark::Conflict,
                _ => Mark::Modified,
            };
            let parts: Vec<&str> = f.path.split('/').collect();
            for end in 1..parts.len() {
                marks.dirs.insert(parts[..end].join("/"));
            }
            let slot = marks.files.entry(f.path.clone()).or_insert(mark);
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

    /// Whether `path` is a folder in this tree, listed or not.
    pub fn has_dir(&self, path: &str) -> bool {
        let name = path.rsplit('/').next().unwrap_or(path);
        self.loaded.get(parent(path)).is_some_and(|l| {
            l.entries
                .iter()
                .any(|e| e.name == name && e.kind == EntryKind::Dir)
        })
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

/// What the filter shows (#127, T3's hide-non-matches): the files whose own name holds a term, then the folders whose
/// own name does, each with every term somewhere in its path and in the list's order; a file under a matching folder
/// that doesn't match itself is left out. A query of only `/` terms (`a/b`) matches whole paths. The first `cap`, and
/// `true` when more matched. Slow on a big list: call it off the UI thread.
pub fn filter_paths(files: &[String], query: &str, cap: usize) -> (Vec<(String, EntryKind)>, bool) {
    let terms = terms(query);
    let by_path = terms.iter().all(|t| t.contains('/'));
    let hit = |path: &str| {
        let lower = path.to_lowercase();
        let name = name_of(&lower);
        terms.iter().all(|t| lower.contains(t.as_str()))
            && (by_path || terms.iter().any(|t| name.contains(t.as_str())))
    };
    let named = files
        .iter()
        .filter(|f| hit(f))
        .map(|f| (f.clone(), EntryKind::File));
    let mut seen = HashSet::new();
    let folders = files
        .iter()
        .filter(|_| !by_path)
        .flat_map(|f| f.match_indices('/').map(move |(at, _)| &f[..at]))
        .filter(|d| hit(d) && seen.insert(*d))
        .map(|d| (d.to_owned(), EntryKind::Dir));
    let mut hits = named.chain(folders);
    let out: Vec<(String, EntryKind)> = hits.by_ref().take(cap).collect();
    let more = hits.next().is_some();
    (out, more)
}

/// The filter's terms: its words, lowercased.
pub fn terms(query: &str) -> Vec<String> {
    query.split_whitespace().map(str::to_lowercase).collect()
}

fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The folders a filter opens (#127): every folder above a hit whose own name holds a term; for a hit matched only
/// through its folders, the ones above the deepest folder whose name holds a term, which stays closed over its
/// files. A hit no single name explains (a typed `a/b`) has every folder open.
pub fn filter_open(hits: &[String], terms: &[String]) -> HashSet<String> {
    let holds = |text: &str| {
        let text = text.to_lowercase();
        terms.iter().any(|t| text.contains(t.as_str()))
    };
    let mut open = HashSet::new();
    for hit in hits {
        let parts: Vec<&str> = hit.split('/').collect();
        let folders = parts.len() - 1;
        let upto = if holds(parts[folders]) {
            folders
        } else {
            parts[..folders]
                .iter()
                .rposition(|p| holds(p))
                .unwrap_or(folders)
        };
        open.extend((1..=upto).map(|n| parts[..n].join("/")));
    }
    open
}

/// The byte ranges of `name` that hold a term, ignoring case, in order and merged.
pub fn name_matches(name: &str, terms: &[String]) -> Vec<std::ops::Range<usize>> {
    let mut found: Vec<std::ops::Range<usize>> = Vec::new();
    for (at, _) in name.char_indices() {
        for t in terms.iter().filter(|t| !t.is_empty()) {
            // The term's length in `name`'s own characters, so a case change of another width can't split one.
            let len = t.chars().count();
            let end = name[at..]
                .char_indices()
                .nth(len)
                .map_or(name.len(), |(i, _)| at + i);
            if name[at..end].to_lowercase() == *t {
                found.push(at..end);
            }
        }
    }
    found.sort_by_key(|r| r.start);
    let mut merged: Vec<std::ops::Range<usize>> = Vec::new();
    for r in found {
        match merged.last_mut() {
            Some(last) if r.start <= last.end => last.end = last.end.max(r.end),
            _ => merged.push(r),
        }
    }
    merged
}

/// A tree holding only `matches` and the folders on their way, every folder on the way open (a matched folder isn't
/// listed until opened), each folder sorted as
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
        // A folder hit stays unlisted: opened, it is read from disk like any folder (#127).
        add(&mut tree, &dir, last, *kind);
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
