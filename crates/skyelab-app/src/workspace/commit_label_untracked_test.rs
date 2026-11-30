//! Acceptance (#52, #123): the button names exactly the ticked files; with nothing ticked it asks for ticks, and
//! with nothing changed it says so. Untracked files are no different: a tick is what puts a file in.

use super::changes_ticks::commit_label;

#[test]
fn the_label_counts_the_ticks_only() {
    assert_eq!(commit_label(0, 3), "Tick files to commit");
    assert_eq!(commit_label(0, 0), "Nothing to commit");
    assert_eq!(commit_label(1, 3), "Commit 1 file");
    assert_eq!(commit_label(2, 3), "Commit 2 files");
}
