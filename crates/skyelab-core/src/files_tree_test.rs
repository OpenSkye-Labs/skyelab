//! Acceptance (#51): the Files tree lists one folder at a time: folders first, sorted, never `.git` or what the
//! folder's `.gitignore` files ignore, and never through a symlink.

use super::{EntryKind, list_dir};
use std::fs;
use std::path::Path;

fn names(root: &Path, rel: &str) -> Vec<(String, EntryKind)> {
    list_dir(root, rel, 100)
        .expect("lists")
        .entries
        .into_iter()
        .map(|e| (e.name, e.kind))
        .collect()
}

fn folder() -> (tempfile::TempDir, std::path::PathBuf) {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().canonicalize().expect("canon").join("app");
    for dir in [
        ".git",
        "src",
        "build",
        "sub/build",
        "sub/node_modules",
        "Zeta",
        "alpha",
        "node_modules",
    ] {
        fs::create_dir_all(root.join(dir)).expect("mkdir");
    }
    for (file, text) in [
        (".gitignore", "/build\nnode_modules/\n*.log\n"),
        (".env.example", "A=1\n"),
        ("b.txt", "b"),
        ("A.md", "a"),
        ("debug.log", "x"),
        ("src/main.rs", "fn main() {}\n"),
        ("src/deep.rs", "\n"),
        (
            "sub/build/out.txt",
            "kept: the anchored rule is the root's only\n",
        ),
        ("sub/.gitignore", "secret.txt\n"),
        ("sub/secret.txt", "x"),
        ("sub/plain.txt", "x"),
        // Hidden only by the root's rules (`*.log`, `node_modules/`): parents' ignore files apply down here.
        ("sub/trace.log", "x"),
        (".git/HEAD", "ref: refs/heads/main\n"),
    ] {
        fs::write(root.join(file), text).expect("write");
    }
    (tmp, root)
}

#[test]
fn folders_come_first_sorted_without_git_or_ignored_entries() {
    let (_tmp, root) = folder();
    let got = names(&root, "");
    let want = [
        ("alpha", EntryKind::Dir),
        ("src", EntryKind::Dir),
        ("sub", EntryKind::Dir),
        ("Zeta", EntryKind::Dir),
        (".env.example", EntryKind::File),
        (".gitignore", EntryKind::File),
        ("A.md", EntryKind::File),
        ("b.txt", EntryKind::File),
    ];
    let want: Vec<_> = want.iter().map(|(n, k)| (n.to_string(), *k)).collect();
    assert_eq!(got, want);
}

#[test]
fn a_subfolder_applies_its_parents_rules_relative_to_them() {
    let (_tmp, root) = folder();
    // The root's anchored `/build` doesn't reach `sub/build`; `sub/.gitignore` hides `secret.txt`.
    assert_eq!(
        names(&root, "sub"),
        vec![
            ("build".to_string(), EntryKind::Dir),
            (".gitignore".to_string(), EntryKind::File),
            ("plain.txt".to_string(), EntryKind::File),
        ]
    );
    // Only the folder asked for: nothing from deeper down.
    assert_eq!(
        names(&root, "src"),
        vec![
            ("deep.rs".to_string(), EntryKind::File),
            ("main.rs".to_string(), EntryKind::File),
        ]
    );
}

#[cfg(unix)]
#[test]
fn symlinks_are_links_and_never_listed_through() {
    let (tmp, root) = folder();
    let outside = tmp.path().canonicalize().expect("canon").join("outside");
    fs::create_dir_all(&outside).expect("mkdir");
    fs::write(outside.join("secret.txt"), "TOKEN").expect("write");
    std::os::unix::fs::symlink(&outside, root.join("out-dir")).expect("link");
    std::os::unix::fs::symlink(outside.join("secret.txt"), root.join("out-file")).expect("link");
    std::os::unix::fs::symlink(root.join("src"), root.join("in-dir")).expect("link");
    let got = names(&root, "");
    for link in ["out-dir", "out-file", "in-dir"] {
        assert!(
            got.contains(&(link.to_string(), EntryKind::Link)),
            "{link} is a link in {got:?}"
        );
    }
    for rel in [
        "out-dir",
        "in-dir",
        "../outside",
        outside.to_str().expect("utf-8"),
    ] {
        assert!(list_dir(&root, rel, 100).is_err(), "{rel} is refused");
    }
}

#[test]
fn a_path_outside_the_root_is_refused() {
    let (_tmp, root) = folder();
    assert!(list_dir(&root, "..", 100).is_err());
    assert!(list_dir(&root, "src/../..", 100).is_err());
    assert!(
        list_dir(&root, "src/main.rs", 100).is_err(),
        "a file isn't a folder"
    );
    assert!(list_dir(&root, "missing", 100).is_err());
}

#[test]
fn a_big_folder_stops_at_the_cap() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().canonicalize().expect("canon");
    for i in 0..30 {
        fs::write(root.join(format!("f{i:02}.txt")), "x").expect("write");
    }
    let got = list_dir(&root, "", 10).expect("lists");
    assert_eq!(got.entries.len(), 10);
    assert!(got.truncated);
    let all = list_dir(&root, "", 30).expect("lists");
    assert_eq!(all.entries.len(), 30);
    assert!(!all.truncated);
}
