//! Changes, files and git on another machine (1.12): a thread's (or a project's) folder there, read and acted on by
//! that machine with the same code its own panels use. Nothing here names an account, a token or a config dir: the
//! serving machine runs git and gh under the folder's binding there.

use serde::{Deserialize, Serialize};

use crate::resources::clean_to;

/// The minor version that added the `git` call and [`crate::TurnOptions::worktree`].
pub const GIT_SINCE_MINOR: u32 = 12;
/// The most diff text (line text, in bytes) one `changes` reply carries: later files come as too large, so a reply
/// stays well under a client's message limit.
pub const MAX_DIFF_BYTES: usize = 6 << 20;
/// The most entries one `list_dir` reply carries, as the local Files tree lists.
pub const MAX_DIR_ENTRIES: usize = 2_000;
/// The longest relative path a `git` op accepts, in bytes.
pub const MAX_GIT_PATH: usize = 4096;
/// The longest commit message, PR title or PR body a `git` op accepts, in bytes.
pub const MAX_GIT_TEXT: usize = 64 << 10;
/// How long a commit, push, pull or PR may take there (hooks, GitHub): the serving app and a client wait this long.
pub const GIT_WRITE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(180);
/// The most paths one `commit` names.
pub const MAX_COMMIT_PATHS: usize = 10_000;
/// The minor version that added `files`, `status`, `branches`, `switch` and `create_branch` (the composer's `@` menu,
/// the Files tab's marks and the footer's branch picker on another machine's thread).
pub const GIT_MORE_SINCE_MINOR: u32 = 14;
/// The most paths one `files` or `status` reply lists.
pub const MAX_LISTED_FILES: usize = 50_000;
/// The most branches one `branches` reply lists, and the longest name, in bytes.
pub const MAX_BRANCHES: usize = 1_000;
pub const MAX_BRANCH_NAME: usize = 255;

/// Whose folder a `git` call reads: a thread's (its worktree, else its folder) or, before a new thread exists, its
/// project's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GitAt {
    Thread(i64),
    Project(i64),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum GitOp {
    /// Every changed file with its status and diff rows, against `HEAD` or the worktree's base, untracked files
    /// included: what the Changes tab shows. Answered with [`GitReply::Changes`].
    Changes {
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        ignore_whitespace: bool,
    },
    /// One changed file's diff rows (a repo-relative path from `changes`). Answered with [`GitReply::Changes`]
    /// holding that file only.
    FileDiff {
        path: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        ignore_whitespace: bool,
    },
    /// The entries of a folder (`/`-separated, relative to the folder; `""` is the folder). [`GitReply::Dir`].
    ListDir { path: String },
    /// A file's text, 2 MB at most, or that it is binary or too large. [`GitReply::File`].
    ReadFile { path: String },
    /// The folder's branch and how it stands against its upstream. [`GitReply::Branch`].
    Branch,
    /// Commits the ticked `paths` (repo-relative; empty: every change) with `message`, only while the working tree
    /// is still `tree`, the snapshot `changes` answered with. [`GitReply::Done`].
    Commit {
        message: String,
        #[serde(default)]
        paths: Vec<String>,
        tree: String,
    },
    /// Pushes the branch through the folder's GitHub login there. [`GitReply::Done`].
    Push,
    /// Fast-forwards to the upstream there. [`GitReply::Done`].
    Pull,
    /// Opens a PR for the branch there and records it on the thread. [`GitReply::PrOpened`].
    CreatePr { title: String, body: String },
    /// The files git tracks or would add in the folder, relative to it (1.14). [`GitReply::Files`].
    Files,
    /// The folder's changed files with their status, without the diff (1.14). [`GitReply::Status`].
    Status,
    /// The repo's local branches and the checked-out one (1.14). [`GitReply::Branches`].
    Branches,
    /// Switches the thread's checkout to local branch `branch`, refused while its agent works there or while the
    /// folder has uncommitted changes (1.14). [`GitReply::Done`].
    Switch { branch: String },
    /// Creates branch `branch` at `HEAD` and checks it out, as the local picker's Create does (1.14).
    /// [`GitReply::Done`].
    CreateBranch { branch: String },
}

impl GitOp {
    /// Reads nothing but the folder: needs the browse scope there. The rest act on the thread.
    pub fn reads(&self) -> bool {
        match self {
            GitOp::Changes { .. }
            | GitOp::FileDiff { .. }
            | GitOp::ListDir { .. }
            | GitOp::ReadFile { .. }
            | GitOp::Branch
            | GitOp::Files
            | GitOp::Status
            | GitOp::Branches => true,
            GitOp::Commit { .. }
            | GitOp::Push
            | GitOp::Pull
            | GitOp::CreatePr { .. }
            | GitOp::Switch { .. }
            | GitOp::CreateBranch { .. } => false,
        }
    }

    /// Came with 1.14: never sent to an older machine.
    pub fn since_1_14(&self) -> bool {
        matches!(
            self,
            GitOp::Files
                | GitOp::Status
                | GitOp::Branches
                | GitOp::Switch { .. }
                | GitOp::CreateBranch { .. }
        )
    }

    /// `Some(why)` when a value is out of bounds: refused before anything runs.
    pub fn bad(&self) -> Option<&'static str> {
        let long_path = |p: &String| p.len() > MAX_GIT_PATH || p.contains('\0');
        let long_text = |t: &String| t.len() > MAX_GIT_TEXT || t.contains('\0');
        match self {
            GitOp::FileDiff { path, .. } | GitOp::ListDir { path } | GitOp::ReadFile { path }
                if long_path(path) =>
            {
                Some("that path is too long")
            }
            GitOp::Commit {
                message,
                paths,
                tree,
            } => {
                if long_text(message) || message.trim().is_empty() {
                    Some("write a commit message, up to 64 KB")
                } else if paths.len() > MAX_COMMIT_PATHS || paths.iter().any(long_path) {
                    Some("too many files to commit at once")
                } else if !is_object_id(tree) {
                    Some("refresh the changes, then commit")
                } else {
                    None
                }
            }
            GitOp::CreatePr { title, body } if long_text(title) || long_text(body) => {
                Some("a PR title and body can be up to 64 KB each")
            }
            GitOp::CreatePr { title, .. } if title.trim().is_empty() => Some("write a PR title"),
            GitOp::Switch { branch } | GitOp::CreateBranch { branch }
                if branch.trim().is_empty()
                    || branch.len() > MAX_BRANCH_NAME
                    || branch.chars().any(char::is_control) =>
            {
                Some("that isn't a branch name")
            }
            _ => None,
        }
    }
}

/// A git object id: 40 (SHA-1) or 64 (SHA-256) hex digits.
fn is_object_id(s: &str) -> bool {
    matches!(s.len(), 40 | 64) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "data", rename_all = "snake_case")]
pub enum GitReply {
    Changes(WireChanges),
    Dir(DirListing),
    File(FileContent),
    Branch(BranchInfo),
    /// A commit, push or pull ran: what to show ("Committed 1a2b3c4d", "Pushed to origin/x").
    Done {
        note: String,
    },
    PrOpened {
        url: String,
    },
    /// Folder-relative, `/`-separated (1.14).
    Files(Vec<String>),
    /// Named from the folder, `/`-separated, as the Files tree names them (1.14).
    Status(Vec<ChangedFile>),
    Branches(BranchList),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileStatus {
    Added,
    Modified,
    Deleted,
    Renamed,
    Copied,
    TypeChanged,
    Unmerged,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangedFile {
    /// Repo-relative, `/`-separated.
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_path: Option<String>,
    pub status: FileStatus,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub binary: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineKind {
    Context,
    Added,
    Removed,
}

/// One row of the diff, in order: a file's header row, then its hunks and lines.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "row", rename_all = "snake_case")]
pub enum DiffRow {
    /// Index into [`WireChanges::files`].
    File {
        file: usize,
    },
    Hunk {
        header: String,
    },
    Line {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        old: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        new: Option<u32>,
        kind: LineKind,
        text: String,
    },
    /// No lines to show, and why ("Binary file").
    Note {
        text: String,
    },
    /// More diff lines than the caps allow.
    TooLarge {
        lines: usize,
    },
}

/// What the Changes tab shows, as the serving machine read it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireChanges {
    pub files: Vec<ChangedFile>,
    pub rows: Vec<DiffRow>,
    /// The working tree's snapshot, the same before and after the read (else `None`: commit is refused). `commit`
    /// sends it back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tree: Option<String>,
    /// How many files have a change to commit.
    #[serde(default)]
    pub uncommitted: usize,
    /// Every path with a change to commit (a rename's old path too), and the untracked ones among them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pending: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub untracked: Vec<String>,
    /// What the thread changed since its first turn there, when known: the commit ticks follow these.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_paths: Option<Vec<String>>,
}

impl WireChanges {
    /// Rows past [`MAX_DIFF_BYTES`] of line text turn into one "too large" row per file, so the reply stays bounded.
    pub fn bounded(mut self) -> Self {
        let mut left = MAX_DIFF_BYTES;
        let mut out = Vec::with_capacity(self.rows.len());
        let mut cut: Option<usize> = None;
        for row in self.rows {
            if let DiffRow::File { .. } = row {
                if let Some(n) = cut.take() {
                    out.push(DiffRow::TooLarge { lines: n });
                }
                out.push(row);
                continue;
            }
            if let Some(n) = cut.as_mut() {
                *n += usize::from(matches!(row, DiffRow::Line { .. }));
                continue;
            }
            match row {
                DiffRow::Line { ref text, .. } if text.len() > left => {
                    left = 0;
                    cut = Some(1);
                }
                DiffRow::Line { ref text, .. } => {
                    left -= text.len();
                    out.push(row);
                }
                other => out.push(other),
            }
        }
        if let Some(n) = cut {
            out.push(DiffRow::TooLarge { lines: n });
        }
        self.rows = out;
        self
    }

    /// Only the files `keep` takes (by path), with their rows; the rest, and their paths in `pending`, `untracked` and
    /// `thread_paths`, are gone as if they had never changed. A rename is kept only when both its paths are.
    pub fn retain_files(mut self, keep: impl Fn(&str) -> bool) -> Self {
        let kept: Vec<bool> = (self.files.iter())
            .map(|f| keep(&f.path) && f.old_path.as_deref().is_none_or(&keep))
            .collect();
        let mut index = Vec::with_capacity(kept.len());
        let mut n = 0;
        for k in &kept {
            index.push(k.then_some(n));
            n += usize::from(*k);
        }
        let mut on = true;
        self.rows.retain_mut(|row| {
            if let DiffRow::File { file } = row {
                match index.get(*file).copied().flatten() {
                    Some(i) => (*file, on) = (i, true),
                    None => on = false,
                }
            }
            on
        });
        let mut i = 0;
        self.files.retain(|_| {
            i += 1;
            kept[i - 1]
        });
        self.pending.retain(|p| keep(p));
        self.untracked.retain(|p| keep(p));
        if let Some(t) = self.thread_paths.as_mut() {
            t.retain(|p| keep(p));
        }
        // Never more than the files still shown: a dropped hidden file isn't counted either.
        self.uncommitted = self
            .uncommitted
            .min(self.pending.len())
            .min(self.files.len());
        self
    }

    /// A row naming a file that isn't listed would index past `files`: a client drops those.
    pub fn consistent(&self) -> bool {
        self.rows
            .iter()
            .all(|r| !matches!(r, DiffRow::File { file } if *file >= self.files.len()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryKind {
    Dir,
    File,
    Link,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirEntry {
    pub name: String,
    pub kind: EntryKind,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirListing {
    pub entries: Vec<DirEntry>,
    /// The folder holds more than were sent.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub truncated: bool,
}

impl DirListing {
    /// At most [`MAX_DIR_ENTRIES`], and no name a client could not ask for again (a separator, `..`, control or
    /// invisible characters): names go back to that machine as paths.
    pub fn bounded(mut self) -> Self {
        let before = self.entries.len();
        self.entries.retain(|e| {
            !e.name.is_empty()
                && e.name != "."
                && e.name != ".."
                && !e.name.contains(['/', '\\'])
                && clean_to(&e.name, 255) == e.name
        });
        self.truncated |= self.entries.len() > MAX_DIR_ENTRIES || before > self.entries.len();
        self.entries.truncate(MAX_DIR_ENTRIES);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "file", content = "data", rename_all = "snake_case")]
pub enum FileContent {
    Text(String),
    /// Not text (or an image, which the preview here doesn't fetch from another machine).
    Binary,
    /// Over the preview's size cap: the size in bytes.
    TooLarge(u64),
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BranchInfo {
    /// `None` on a detached HEAD or outside a repo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// Commits ahead of and behind the upstream, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ahead_behind: Option<(u32, u32)>,
    /// The folder is a git repo there.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub repo: bool,
    /// Files with a change to commit (staged, unstaged, untracked), as the composer footer counts them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed: Option<usize>,
}

impl BranchInfo {
    /// The branch name as a client keeps it: cleaned and cut.
    pub fn bounded(mut self) -> Self {
        self.branch = self.branch.map(|b| clean_to(&b, 255));
        self
    }
}

/// A repo's local branches (1.14), as the footer's picker lists them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BranchList {
    /// `None` on a detached HEAD.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current: Option<String>,
    /// Most recently committed first.
    #[serde(default)]
    pub local: Vec<String>,
    /// Checked out in another worktree there: git won't switch to them in this one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub elsewhere: Vec<String>,
}

impl BranchList {
    /// As a client keeps it: at most [`MAX_BRANCHES`] names. A name is the branch's identity (a switch sends it back),
    /// so one that can't be shown exactly as it is (too long, a control, invisible or bidi character) is dropped,
    /// never cleaned into another branch's name.
    pub fn bounded(self) -> Self {
        let shown = |b: &String| b.len() <= MAX_BRANCH_NAME && clean_to(b, MAX_BRANCH_NAME) == *b;
        let names = |v: Vec<String>| v.into_iter().filter(shown).take(MAX_BRANCHES).collect();
        Self {
            current: self.current.filter(shown),
            local: names(self.local),
            elsewhere: names(self.elsewhere),
        }
    }
}

/// A `files` or `status` path list as a client keeps it: at most [`MAX_LISTED_FILES`], none too long or holding a
/// NUL, none absolute or climbing out.
pub fn bounded_paths(paths: Vec<String>) -> Vec<String> {
    paths
        .into_iter()
        .filter(|p| plain_path(p))
        .take(MAX_LISTED_FILES)
        .collect()
}

/// A relative path with no drive letter, no empty, `.` or `..` part, no control, invisible or bidi character, within
/// [`MAX_GIT_PATH`].
pub fn plain_path(p: &str) -> bool {
    // No invisible or bidi characters either: a name must look like what it is in the `@` menu and the marks.
    let drive = p.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        && p.as_bytes().get(1) == Some(&b':');
    !p.is_empty()
        && !drive
        && clean_to(p, MAX_GIT_PATH) == p
        && p.len() <= MAX_GIT_PATH
        && !p.chars().any(char::is_control)
        && !p.starts_with('/')
        && p.split(['/', '\\']).all(|c| !matches!(c, "" | "." | ".."))
}
