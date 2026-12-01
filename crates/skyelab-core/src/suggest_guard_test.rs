//! Which folders an import may never suggest an account for (#141): temp and system folders, home, roots, and any
//! folder above another listed folder or above home.

use super::{SuggestionGuard, temp_roots};
use std::path::{Path, PathBuf};

/// A home that doesn't exist and sits outside every temp root, so only the rule under test can block a folder.
fn home() -> PathBuf {
    std::env::current_dir()
        .expect("cwd")
        .ancestors()
        .last()
        .expect("a root")
        .join("skyelab-test-home")
        .join("user")
}

fn blocked(folder: &Path, listed: &[PathBuf]) -> bool {
    SuggestionGuard::new(&home(), listed, &temp_roots()).blocks(folder)
}

#[test]
fn an_ordinary_folder_under_home_can_be_suggested() {
    let folder = home().join("code").join("alpha");
    assert!(!blocked(&folder, std::slice::from_ref(&folder)));
}

#[test]
fn the_os_temp_dir_and_everything_inside_it_is_blocked() {
    let temp = std::env::temp_dir();
    let real = temp.canonicalize().expect("temp dir resolves");
    for f in [
        temp.clone(),
        temp.join("checkout"),
        temp.join("deep").join("er"),
        real.clone(),
        real.join("checkout"),
    ] {
        assert!(blocked(&f, &[]), "{} must get no suggestion", f.display());
    }
    // A real folder inside it, resolved through any link on the way (/var → /private/var on macOS).
    let dir = tempfile::tempdir().expect("tempdir");
    assert!(blocked(dir.path(), &[]));
    assert!(blocked(&dir.path().join("repo"), &[]));
}

#[cfg(unix)]
#[test]
fn system_temp_folders_and_their_contents_are_blocked_as_written() {
    for f in [
        "/tmp",
        "/tmp/x",
        "/private/tmp/x",
        "/var/tmp/x",
        "/var/folders/zz/abc/T/x",
        "/private/var/folders/zz/abc/T/x",
    ] {
        assert!(blocked(Path::new(f), &[]), "{f} must get no suggestion");
    }
}

#[test]
fn home_and_every_folder_above_it_are_blocked() {
    let home = home();
    for f in home.ancestors() {
        assert!(blocked(f, &[]), "{} must get no suggestion", f.display());
    }
}

#[cfg(unix)]
#[test]
fn volume_roots_are_blocked_but_folders_inside_them_are_not() {
    for f in [
        "/",
        "/Volumes/Disk",
        "/mnt/disk",
        "/media/user/disk",
        "/run/media/user/disk",
    ] {
        assert!(blocked(Path::new(f), &[]), "{f} must get no suggestion");
    }
    assert!(!blocked(Path::new("/Volumes/Disk/code/alpha"), &[]));
}

#[test]
fn a_folder_above_another_listed_folder_is_blocked() {
    let parent = home().join("code");
    let child = parent.join("alpha");
    let listed = vec![parent.clone(), child.clone()];
    assert!(blocked(&parent, &listed));
    assert!(!blocked(&child, &listed), "the child itself is fine");
    let sibling = home().join("codebase");
    assert!(
        !blocked(&sibling, &[sibling.clone(), child]),
        "a shared name prefix is not an ancestor"
    );
}
