//! Saved machines in settings.toml: every one is linked (connects at launch) unless turned off.

use crate::AppSettings;

#[test]
fn saved_machines_absorb_recents() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("settings.toml");
    // An older file: a machine switched to (recent), one already linked under another case.
    std::fs::write(
        &path,
        "recent_environments = [\"desk.t.ts.net\", \"Laptop.t.ts.net\"]\nlinked_environments = [\"laptop.t.ts.net\"]\n",
    )
    .expect("write");
    let mut s = AppSettings::load(&path).expect("an older file loads");
    assert!(s.absorb_recent_environments(), "changed");
    assert_eq!(s.linked_environments, ["laptop.t.ts.net", "desk.t.ts.net"]);
    assert!(s.recent_environments.is_empty());
    assert!(
        s.is_environment_enabled("DESK.t.ts.net"),
        "a recent comes back on"
    );
    assert!(!s.absorb_recent_environments(), "once");
    s.save(&path).expect("save");
    assert_eq!(AppSettings::load(&path).expect("load"), s);
}

#[test]
fn save_switch_off_and_on() {
    let mut s = AppSettings::default();
    s.save_environment(" desk.ts.net ");
    s.save_environment("DESK.ts.net");
    s.save_environment("  ");
    assert_eq!(
        s.linked_environments,
        ["desk.ts.net"],
        "once, blank ignored"
    );
    s.set_environment_enabled("Desk.ts.net", false);
    assert!(s.is_linked_environment("desk.ts.net"), "off stays saved");
    assert!(!s.is_environment_enabled("desk.ts.net"));
    s.set_environment_enabled("desk.ts.net", false);
    assert_eq!(s.disabled_environments.len(), 1, "off twice is one entry");
    s.save_environment("desk.ts.net");
    assert!(
        s.is_environment_enabled("desk.ts.net"),
        "saving again turns it on"
    );
    s.set_environment_enabled("other.ts.net", false);
    assert!(
        s.disabled_environments.is_empty(),
        "an unsaved name changes nothing"
    );
}

#[test]
fn forget_drops_a_saved_machine() {
    let mut s = AppSettings::default();
    s.save_environment("a.ts.net");
    s.save_environment("b.ts.net");
    s.set_environment_enabled("b.ts.net", false);
    s.trust_environment_node("b.ts.net", "nB");
    s.forget_environment(" B.ts.net ");
    assert_eq!(s.linked_environments, ["a.ts.net"]);
    assert!(s.disabled_environments.is_empty());
    assert_eq!(
        s.environment_node("b.ts.net"),
        Some("nB"),
        "trust unchanged"
    );
}

#[test]
fn forget_also_stops_delegating_there() {
    let mut s = AppSettings::default();
    s.save_environment("a.ts.net");
    s.set_delegation_target("a.ts.net", true);
    s.forget_environment("A.ts.net");
    s.save_environment("a.ts.net");
    assert!(
        s.delegation.targets.is_empty(),
        "adding it again doesn't bring delegation back"
    );
}
