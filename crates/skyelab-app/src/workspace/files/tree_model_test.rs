//! Acceptance (#51): the Files tree's model without a window: git marks mapped from repo-root paths to the folder's
//! own, folders read only when opened, and the visible rows.

use super::tree_model::{Mark, Marks, RowKind, Tree};
use skyelab_core::files::{Entry, EntryKind, Listing};
use skyelab_git::{ChangeKind, FileChange, Status};
use std::path::{Path, PathBuf};

fn change(path: &str, kind: ChangeKind) -> FileChange {
    FileChange {
        path: PathBuf::from(path),
        orig_path: None,
        kind,
    }
}

fn listing(entries: &[(&str, EntryKind)], truncated: bool) -> Listing {
    Listing {
        entries: entries
            .iter()
            .map(|(name, kind)| Entry {
                name: name.to_string(),
                kind: *kind,
            })
            .collect(),
        truncated,
    }
}

#[test]
fn marks_map_repo_paths_into_a_subfolder() {
    let status = Status {
        staged: vec![change("app/new.rs", ChangeKind::Added)],
        unstaged: vec![
            change("app/src/main.rs", ChangeKind::Modified),
            change("app/clash.rs", ChangeKind::Unmerged),
            change("other/outside.rs", ChangeKind::Modified),
        ],
        untracked: vec![PathBuf::from("app/src/deep/fresh.txt")],
        ignored: Vec::new(),
    };
    let marks = Marks::from_status(&status, Path::new("/repo"), Path::new("/repo/app"));
    assert_eq!(marks.file("new.rs"), Some(Mark::Added));
    assert_eq!(marks.file("src/main.rs"), Some(Mark::Modified));
    assert_eq!(marks.file("clash.rs"), Some(Mark::Conflict));
    assert_eq!(marks.file("src/deep/fresh.txt"), Some(Mark::Untracked));
    assert_eq!(marks.file("outside.rs"), None);
    assert_eq!(marks.file("other/outside.rs"), None);
    assert!(marks.dir_changed("src"));
    assert!(marks.dir_changed("src/deep"));
    assert!(!marks.dir_changed("docs"));
    assert!(!marks.dir_changed(""), "the root row isn't drawn");
}

#[test]
fn a_file_both_staged_and_changed_again_reads_as_its_staged_kind_only_when_new() {
    // `git add new.rs` then an edit: still a new file to the reader.
    let status = Status {
        staged: vec![change("new.rs", ChangeKind::Added)],
        unstaged: vec![change("new.rs", ChangeKind::Modified)],
        ..Status::default()
    };
    let marks = Marks::from_status(&status, Path::new("/r"), Path::new("/r"));
    assert_eq!(marks.file("new.rs"), Some(Mark::Added));
}

#[test]
fn only_open_folders_are_read() {
    let mut tree = Tree::default();
    assert_eq!(tree.to_read(), vec![String::new()], "the root first");
    tree.loaded.insert(
        String::new(),
        listing(
            &[
                ("src", EntryKind::Dir),
                ("docs", EntryKind::Dir),
                ("README.md", EntryKind::File),
            ],
            false,
        ),
    );
    assert!(
        tree.to_read().is_empty(),
        "nothing else until a folder opens"
    );
    tree.open.insert("src".into());
    assert_eq!(tree.to_read(), vec!["src".to_string()]);
    tree.loaded.insert(
        "src".into(),
        listing(
            &[("lib", EntryKind::Dir), ("main.rs", EntryKind::File)],
            false,
        ),
    );
    assert!(
        tree.to_read().is_empty(),
        "src/lib stays unread while closed"
    );
    // A folder open under a closed one is not read either: it isn't on screen.
    tree.open.insert("docs/inner".into());
    assert!(tree.to_read().is_empty());
}

#[test]
fn rows_nest_open_folders_and_note_a_cut_listing() {
    let mut tree = Tree::default();
    tree.loaded.insert(
        String::new(),
        listing(
            &[
                ("src", EntryKind::Dir),
                ("README.md", EntryKind::File),
                ("link", EntryKind::Link),
            ],
            false,
        ),
    );
    tree.loaded
        .insert("src".into(), listing(&[("main.rs", EntryKind::File)], true));
    let closed: Vec<_> = tree.rows().iter().map(|r| r.path.clone()).collect();
    assert_eq!(closed, ["src", "README.md", "link"]);

    tree.open.insert("src".into());
    let rows = tree.rows();
    let seen: Vec<_> = rows
        .iter()
        .map(|r| (r.path.as_str(), r.name.as_str(), r.depth))
        .collect();
    assert_eq!(seen[0], ("src", "src", 0));
    assert_eq!(seen[1], ("src/main.rs", "main.rs", 1));
    assert!(matches!(rows[0].kind, RowKind::Dir { open: true }));
    assert!(
        matches!(rows[2].kind, RowKind::More(1)),
        "a cut listing ends with a note row: {:?}",
        rows[2].kind
    );
    assert_eq!(rows[2].depth, 1);
    assert!(matches!(rows[4].kind, RowKind::Link));
}

#[test]
fn an_open_folder_not_read_yet_shows_open_and_empty() {
    let mut tree = Tree::default();
    tree.loaded
        .insert(String::new(), listing(&[("src", EntryKind::Dir)], false));
    tree.open.insert("src".into());
    let rows = tree.rows();
    assert_eq!(rows.len(), 1);
    assert!(matches!(rows[0].kind, RowKind::Dir { open: true }));
}
