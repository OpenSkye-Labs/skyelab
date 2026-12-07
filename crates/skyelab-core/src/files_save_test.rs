//! Acceptance: the Preview tab's saves write only inside the thread's folder, atomically, keeping the file's
//! permissions, and never over a file that changed on disk since it was loaded.

use super::files::{Saved, save_text};
use std::fs;

#[test]
fn save_writes_when_the_file_is_as_loaded() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.txt"), "old\r\n").unwrap();
    let r = save_text(dir.path(), "a.txt".as_ref(), "new\r\n", Some("old\r\n")).unwrap();
    assert_eq!(r, Saved::Written);
    assert_eq!(
        fs::read_to_string(dir.path().join("a.txt")).unwrap(),
        "new\r\n"
    );
    let leftovers: Vec<_> = fs::read_dir(dir.path()).unwrap().collect();
    assert_eq!(leftovers.len(), 1, "no temp file left behind");
}

#[test]
fn save_reports_a_changed_file() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.txt"), "agent wrote this").unwrap();
    let r = save_text(dir.path(), "a.txt".as_ref(), "mine", Some("old")).unwrap();
    assert_eq!(r, Saved::Changed, "the disk differs from what was loaded");
    assert_eq!(
        fs::read_to_string(dir.path().join("a.txt")).unwrap(),
        "agent wrote this",
        "nothing written"
    );
    // Overwrite: no base to compare.
    assert_eq!(
        save_text(dir.path(), "a.txt".as_ref(), "mine", None).unwrap(),
        Saved::Written
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("a.txt")).unwrap(),
        "mine"
    );
}

#[test]
fn save_refuses_dotdot_and_foreign_paths() {
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("proj");
    fs::create_dir(&root).unwrap();
    fs::write(parent.path().join("outside.txt"), "keep").unwrap();
    assert!(save_text(&root, "../outside.txt".as_ref(), "x", None).is_err());
    assert!(save_text(&root, &parent.path().join("outside.txt"), "x", None).is_err());
    assert_eq!(
        fs::read_to_string(parent.path().join("outside.txt")).unwrap(),
        "keep"
    );
}

#[cfg(unix)]
#[test]
fn save_refuses_a_symlink_out() {
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("proj");
    fs::create_dir(&root).unwrap();
    let outside = parent.path().join("secret.txt");
    fs::write(&outside, "keep").unwrap();
    std::os::unix::fs::symlink(&outside, root.join("link.txt")).unwrap();
    std::os::unix::fs::symlink(parent.path(), root.join("up")).unwrap();
    assert!(save_text(&root, "link.txt".as_ref(), "x", None).is_err());
    assert!(save_text(&root, "up/secret.txt".as_ref(), "x", None).is_err());
    assert_eq!(fs::read_to_string(&outside).unwrap(), "keep");
    assert!(
        fs::symlink_metadata(root.join("link.txt"))
            .unwrap()
            .file_type()
            .is_symlink(),
        "the link itself is untouched"
    );
}

#[cfg(unix)]
#[test]
fn a_symlink_inside_the_folder_saves_through_to_its_target() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("real.txt"), "old").unwrap();
    std::os::unix::fs::symlink(dir.path().join("real.txt"), dir.path().join("alias.txt")).unwrap();
    save_text(dir.path(), "alias.txt".as_ref(), "new", Some("old")).unwrap();
    assert_eq!(
        fs::read_to_string(dir.path().join("real.txt")).unwrap(),
        "new"
    );
    assert!(
        fs::symlink_metadata(dir.path().join("alias.txt"))
            .unwrap()
            .file_type()
            .is_symlink()
    );
}

#[cfg(unix)]
#[test]
fn save_keeps_permissions() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("run.sh");
    fs::write(&file, "#!/bin/sh\n").unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o751)).unwrap();
    save_text(dir.path(), "run.sh".as_ref(), "#!/bin/sh\necho hi\n", None).unwrap();
    assert_eq!(
        fs::metadata(&file).unwrap().permissions().mode() & 0o777,
        0o751
    );
}

#[test]
fn save_refuses_a_missing_file_and_a_folder() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("sub")).unwrap();
    assert!(save_text(dir.path(), "gone.txt".as_ref(), "x", None).is_err());
    assert!(save_text(dir.path(), "sub".as_ref(), "x", None).is_err());
    assert!(!dir.path().join("gone.txt").exists());
}

/// Save to workspace (#335): a new file only, inside the folder; an existing one is reported, not replaced.
#[test]
fn create_writes_a_new_file_and_never_overwrites() {
    use super::files::{Created, create_text};
    let dir = tempfile::tempdir().unwrap();
    let r = create_text(dir.path(), "plan.md".as_ref(), "# Plan\n").unwrap();
    assert_eq!(r, Created::Written);
    assert_eq!(
        fs::read_to_string(dir.path().join("plan.md")).unwrap(),
        "# Plan\n"
    );
    let again = create_text(dir.path(), "plan.md".as_ref(), "other").unwrap();
    assert_eq!(again, Created::Exists, "asks before replacing");
    assert_eq!(
        fs::read_to_string(dir.path().join("plan.md")).unwrap(),
        "# Plan\n"
    );
}

#[test]
fn create_refuses_paths_out_of_the_folder() {
    use super::files::create_text;
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("proj");
    fs::create_dir_all(&root).unwrap();
    let outside = tmp.path().join("out.md");
    for p in ["../out.md", outside.to_str().unwrap()] {
        assert!(create_text(&root, p.as_ref(), "x").is_err(), "{p}");
    }
    assert!(!outside.exists());
}

/// A link at the plan's name (`plan.md -> .git/config`, from the agent or a cloned repo) is never offered for
/// Replace, and Replace itself refuses one swapped in while its dialog was open.
#[cfg(unix)]
#[test]
fn a_link_at_the_name_is_never_created_through_or_replaced() {
    use super::files::{create_text, replace_text};
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("proj");
    fs::create_dir_all(root.join(".git")).unwrap();
    fs::write(root.join(".git/config"), "[core]\n").unwrap();
    std::os::unix::fs::symlink(".git/config", root.join("plan.md")).unwrap();
    let victim = tmp.path().join("victim.md");
    std::os::unix::fs::symlink(&victim, root.join("out.md")).unwrap();
    for name in ["plan.md", "out.md"] {
        let made = create_text(&root, name.as_ref(), "x");
        assert!(made.is_err(), "{name}: {made:?}");
        assert!(replace_text(&root, name.as_ref(), "x").is_err(), "{name}");
    }
    assert_eq!(
        fs::read_to_string(root.join(".git/config")).unwrap(),
        "[core]\n"
    );
    assert!(!victim.exists(), "nothing written through the link");
}

#[test]
fn replace_writes_over_a_file_in_the_folder_only() {
    use super::files::replace_text;
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("proj");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("plan.md"), "old").unwrap();
    replace_text(&root, "plan.md".as_ref(), "new").unwrap();
    assert_eq!(fs::read_to_string(root.join("plan.md")).unwrap(), "new");
    fs::write(tmp.path().join("out.md"), "keep").unwrap();
    assert!(replace_text(&root, "../out.md".as_ref(), "x").is_err());
    assert_eq!(
        fs::read_to_string(tmp.path().join("out.md")).unwrap(),
        "keep"
    );
}

#[cfg(unix)]
#[test]
fn open_file_neither_waits_on_a_fifo_nor_follows_a_link() {
    use super::files::open_file;
    let tmp = tempfile::tempdir().unwrap();
    let fifo = tmp.path().join("shot.png");
    let made = std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .unwrap();
    assert!(made.success());
    assert!(
        open_file(&fifo).is_err(),
        "a FIFO is refused at once, not waited on"
    );
    fs::write(tmp.path().join("real.png"), "x").unwrap();
    std::os::unix::fs::symlink(tmp.path().join("real.png"), tmp.path().join("link.png")).unwrap();
    assert!(open_file(&tmp.path().join("link.png")).is_err());
    assert!(open_file(&tmp.path().join("real.png")).is_ok());
}
