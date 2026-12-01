//! A folder above another listed folder gets no suggestion, even when that listed folder is a broken link.

#![cfg(unix)]

use skyelab_core::SuggestionGuard;

#[test]
fn a_parent_of_a_listed_broken_link_is_still_blocked() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let home = tmp.path().join("home");
    let code = home.join("code");
    std::fs::create_dir_all(&code).expect("code dir");
    let alpha = code.join("alpha");
    std::os::unix::fs::symlink(code.join("gone"), &alpha).expect("symlink");

    // No temp roots, so only the parent rule can block `code`.
    let guard = SuggestionGuard::new(&home, &[code.clone(), alpha.clone()], &[]);
    assert!(guard.blocks(&alpha), "the broken link itself is blocked");
    assert!(
        guard.blocks(&code),
        "PARENT_OF_LISTED_NOT_BLOCKED: {} sits above listed {}",
        code.display(),
        alpha.display()
    );
}
