use crate::update::{Asset, CHECKSUMS, RELEASES_PAGE};
use crate::update_install::*;
use std::path::Path;

#[test]
fn a_translocated_bundle_is_recognised_by_its_path() {
    let moved = Path::new("/private/var/folders/ab/cd/T/AppTranslocation/0A1B-2C3D/d/SkyeLab.app");
    assert!(translocated(moved));
    assert!(!translocated(Path::new("/Applications/SkyeLab.app")));
    // Only a whole component counts.
    assert!(!translocated(Path::new(
        "/opt/AppTranslocationNotes/SkyeLab.app"
    )));
}

#[test]
fn a_translocated_install_is_refused_before_anything_downloads() {
    let target = Path::new("/private/var/folders/ab/T/AppTranslocation/0A1B/d/SkyeLab.app");
    let install = Install::MacApp(target.to_owned());
    let assets: Vec<Asset> = ["SkyeLab_0.3.0_aarch64.dmg", CHECKSUMS]
        .into_iter()
        .map(|name| Asset {
            name: name.into(),
            url: format!("{RELEASES_PAGE}download/v0.3.0/{name}"),
        })
        .collect();
    let dir = tempfile::tempdir().expect("tempdir");
    let mut fetched = 0;
    let err = prepare(
        &install,
        &assets,
        "v0.3.0",
        "aarch64",
        dir.path(),
        &mut |_, _, _| {
            fetched += 1;
            Ok(())
        },
        &mut |_, _| {},
    )
    .expect_err("translocated");
    assert_eq!(fetched, 0, "nothing is downloaded");
    assert_eq!(err.to_string(), TRANSLOCATED);
    assert!(TRANSLOCATED.contains("Applications") && TRANSLOCATED.contains("reopen"));
    assert_eq!(blocked(&install), Some(TRANSLOCATED));
    assert_eq!(
        blocked(&Install::MacApp("/Applications/SkyeLab.app".into())),
        None
    );
}

#[cfg(unix)]
#[test]
fn a_folder_it_cannot_write_to_is_refused_up_front() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = tempfile::tempdir().expect("tempdir");
    let target = dir.path().join("SkyeLab.app");
    std::fs::create_dir(&target).expect("mkdir");
    let theirs = dir.path().join(".SkyeLab.app.probe");
    std::fs::create_dir(&theirs).expect("mkdir");
    preflight(&Install::MacApp(target.clone())).expect("writable");
    assert_eq!(
        std::fs::read_dir(dir.path()).expect("dir").count(),
        2,
        "the probe is cleaned up and an entry it didn't make is kept"
    );
    assert!(theirs.is_dir());
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o555)).expect("chmod");
    let err = preflight(&Install::MacApp(target)).expect_err("read-only");
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o755)).expect("chmod");
    assert!(err.to_string().contains("can't write"), "{err}");
    preflight(&Install::Deb).expect("a package is saved to Downloads");
}
