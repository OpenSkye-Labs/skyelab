//! Acceptance (#52): with nothing ticked, Commit takes the tracked changes only and says so; untracked files go in
//! only when ticked, and with nothing but untracked files there is nothing to commit until one is ticked.

use super::changes_publish::{commit_label, untracked_note};

#[test]
fn nothing_ticked_commits_tracked_changes_only() {
    assert_eq!(commit_label(0, 3, 1), "Commit 3 changed files");
    assert_eq!(commit_label(0, 1, 0), "Commit 1 changed file");
    assert_eq!(commit_label(0, 0, 2), "Tick files to commit");
    assert_eq!(commit_label(0, 0, 0), "Nothing to commit");
    assert_eq!(commit_label(2, 3, 1), "Commit 2 files");
    assert_eq!(commit_label(1, 3, 1), "Commit 1 file");
}

#[test]
fn the_note_names_the_untracked_files_left_out() {
    assert_eq!(
        untracked_note(0, 1).as_deref(),
        Some("1 untracked file not included: tick it to add it")
    );
    assert_eq!(
        untracked_note(0, 2).as_deref(),
        Some("2 untracked files not included: tick them to add them")
    );
    assert_eq!(untracked_note(0, 0), None);
    assert_eq!(untracked_note(1, 2), None, "ticks say exactly what goes in");
}
