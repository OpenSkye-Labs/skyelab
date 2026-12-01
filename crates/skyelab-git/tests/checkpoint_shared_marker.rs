//! A shared turn's marker: kept beside the thread's checkpoints, never listed as a turn, read back with the
//! other threads' paths, and deleted with the thread. Every checkpoint carries the time it was taken.

use std::path::{Path, PathBuf};
use std::process::Command;

use skyelab_git::{
    all_checkpoints, capture_base, capture_checkpoint, checkpoints, delete_checkpoints,
    mark_shared, shared_turns, turn_bases,
};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn repo() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().expect("tmp");
    let repo = std::fs::canonicalize(tmp.path()).expect("canon");
    git(&repo, &["init", "-q", "-b", "main"]);
    std::fs::write(repo.join("a.txt"), "one\n").expect("write");
    (tmp, repo)
}

#[test]
fn a_shared_marker_sits_beside_the_checkpoints_and_goes_with_them() {
    let (_tmp, repo) = repo();
    let before = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_secs() as i64;
    capture_checkpoint(&repo, "t1-1", 0).expect("cp0");
    capture_checkpoint(&repo, "t1-1", 1).expect("cp1");
    capture_checkpoint(&repo, "t2-2", 0).expect("other cp0");
    let others = vec!["b.txt".to_owned(), "odd\nname.txt".to_owned()];
    mark_shared(&repo, "t1-1", 1, &others).expect("mark");

    let listed = checkpoints(&repo, "t1-1").expect("list");
    assert_eq!(listed.iter().map(|c| c.turn).collect::<Vec<_>>(), [0, 1]);
    assert!(listed.iter().all(|c| c.time >= before), "{listed:?}");

    let shared = shared_turns(&repo, "t1-1").expect("shared");
    assert_eq!(shared.len(), 1);
    assert_eq!(shared[&1], others);
    assert!(shared_turns(&repo, "t2-2").expect("none").is_empty());

    let mut all: Vec<_> = all_checkpoints(&repo)
        .expect("all")
        .into_iter()
        .map(|(k, c)| (k, c.turn))
        .collect();
    all.sort();
    assert_eq!(
        all,
        [("t1-1".into(), 0), ("t1-1".into(), 1), ("t2-2".into(), 0)]
    );

    delete_checkpoints(&repo, "t1-1").expect("delete");
    assert!(shared_turns(&repo, "t1-1").expect("gone").is_empty());
    assert!(
        git(&repo, &["for-each-ref", "refs/skyelab/checkpoints/t1-1/"]).is_empty(),
        "the marker is deleted with the checkpoints"
    );
}

#[test]
fn a_long_others_list_still_marks_the_turn() {
    let (_tmp, repo) = repo();
    capture_checkpoint(&repo, "t1-1", 1).expect("cp1");
    // Far past one command-line argument's limit.
    let others: Vec<String> = (0..20_000)
        .map(|i| format!("some/deep/folder/file-{i:08}.txt"))
        .collect();
    mark_shared(&repo, "t1-1", 1, &others).expect("MARK_FAILED");
    assert_eq!(shared_turns(&repo, "t1-1").expect("read")[&1].len(), 20_000);
}

#[test]
fn turn_starts_are_kept_apart_from_the_checkpoints() {
    let (_tmp, repo) = repo();
    capture_checkpoint(&repo, "t1-1", 0).expect("cp0");
    capture_checkpoint(&repo, "t1-1", 1).expect("cp1");
    std::fs::write(repo.join("between.txt"), "made between turns\n").expect("write");
    let base = capture_base(&repo, "t1-1", 2).expect("base");
    assert_eq!(
        checkpoints(&repo, "t1-1")
            .expect("list")
            .iter()
            .map(|c| c.turn)
            .collect::<Vec<_>>(),
        [0, 1],
        "a start is no checkpoint"
    );
    let bases = turn_bases(&repo, "t1-1").expect("bases");
    assert_eq!(
        (bases.len(), bases[0].turn, bases[0].tree.as_str()),
        (1, 2, base.as_str())
    );
    assert_ne!(
        checkpoints(&repo, "t1-1").expect("list")[1].tree,
        base,
        "checkpoint 1 is not rewritten"
    );
    assert!(
        all_checkpoints(&repo)
            .expect("all")
            .iter()
            .any(|(k, c)| k == "t1-1" && c.turn == 2)
    );
    delete_checkpoints(&repo, "t1-1").expect("delete");
    assert!(turn_bases(&repo, "t1-1").expect("none").is_empty());
}
