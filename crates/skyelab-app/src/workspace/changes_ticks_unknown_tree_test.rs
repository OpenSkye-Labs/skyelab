//! A thread with a checkpoint whose tree couldn't be read this load ticks none of its pre-thread edits.

use super::changes_model::{ChangedFile, Changes};
use super::changes_ticks::default_ticks;
use std::path::{Path, PathBuf};

#[test]
fn an_unknown_tree_never_ticks_pre_thread_edits() {
    let file = |p: &str| ChangedFile {
        path: p.into(),
        old_path: None,
        kind: skyelab_git::ChangeKind::Modified,
        binary: false,
        first_row: 0,
    };
    let c = Changes {
        files: vec![file("README.md"), file("made.txt")],
        pending: ["README.md", "made.txt"].map(PathBuf::from).into(),
        checkpoints: vec![skyelab_git::Checkpoint { turn: 0, tree: "x".into(), time: 0 }],
        tree: None,
        thread_paths: None,
        ..Default::default()
    };
    assert!(!default_ticks(&c).contains(Path::new("README.md")), "PRE_THREAD_TICKED");
}

#[test]
fn an_untracked_file_from_before_the_thread_stays_unticked_when_it_changes() {
    let file = |p: &str| ChangedFile {
        path: p.into(),
        old_path: None,
        kind: skyelab_git::ChangeKind::Added,
        binary: false,
        first_row: 0,
    };
    let c = Changes {
        files: vec![file(".env"), file("made.txt")],
        pending: [".env", "made.txt"].map(PathBuf::from).into(),
        untracked: [".env", "made.txt"].map(PathBuf::from).into(),
        checkpoints: vec![skyelab_git::Checkpoint { turn: 0, tree: "x".into(), time: 0 }],
        // Both differ from checkpoint 0; only made.txt is new since.
        thread_paths: Some([".env", "made.txt"].map(PathBuf::from).into()),
        thread_added: ["made.txt"].map(PathBuf::from).into(),
        ..Default::default()
    };
    let ticked = default_ticks(&c);
    assert!(!ticked.contains(Path::new(".env")), "OLD_UNTRACKED_TICKED");
    assert!(ticked.contains(Path::new("made.txt")));
}
