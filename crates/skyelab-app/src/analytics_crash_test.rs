//! The crash hook: it chains to the hook before it, spools only with consent on, and the next launch reports the
//! crash once.

use crate::analytics::{self, Sink, Start};
use std::sync::atomic::{AtomicUsize, Ordering};

static BEFORE: AtomicUsize = AtomicUsize::new(0);

fn launch(consent: bool, dir: &std::path::Path) {
    analytics::start(Start {
        consent: Some(consent),
        sink: Some(Sink::Log),
        dir: Some(dir.join("data")),
        log: Some(dir.join("events.jsonl")),
    });
}

fn crash_lines(dir: &std::path::Path) -> usize {
    std::fs::read_to_string(dir.join("events.jsonl"))
        .unwrap_or_default()
        .lines()
        .filter(|l| l.contains("\"event\":\"crash\""))
        .count()
}

#[test]
fn a_crash_is_spooled_then_sent_once_by_the_next_launch() {
    std::panic::set_hook(Box::new(|_| {
        BEFORE.fetch_add(1, Ordering::SeqCst);
    }));
    let dir = tempfile::tempdir().expect("tempdir");
    let spool = dir.path().join("data").join(skyelab_core::analytics::SPOOL);

    // Consent off: the earlier hook runs, nothing is spooled.
    launch(false, dir.path());
    let _ = std::panic::catch_unwind(|| panic!("boom"));
    assert_eq!(BEFORE.load(Ordering::SeqCst), 1, "the earlier hook ran");
    assert!(!spool.exists());

    // Consent on: spooled, with no path inside.
    launch(true, dir.path());
    let _ = std::panic::catch_unwind(|| panic!("boom"));
    assert_eq!(BEFORE.load(Ordering::SeqCst), 2);
    let text = std::fs::read_to_string(&spool).expect("spooled");
    assert!(
        text.contains("\"crate\":\"skyelab-app\"") && !text.contains('/'),
        "{text}"
    );
    assert_eq!(crash_lines(dir.path()), 0, "not sent from the hook");

    // Next launch: sent once, spool gone; another launch sends nothing more.
    launch(true, dir.path());
    assert_eq!(crash_lines(dir.path()), 1);
    assert!(!spool.exists());
    launch(true, dir.path());
    assert_eq!(crash_lines(dir.path()), 1);
}

#[test]
fn a_spool_left_while_consent_is_off_is_deleted_unsent() {
    let dir = tempfile::tempdir().expect("tempdir");
    let data = dir.path().join("data");
    let crash = skyelab_core::analytics::crash_event("crates/skyelab-app/src/lib.rs", 1, None);
    skyelab_core::analytics::write_spool(&data, &crash).expect("spool");
    launch(false, dir.path());
    assert!(!data.join(skyelab_core::analytics::SPOOL).exists());
    assert_eq!(crash_lines(dir.path()), 0);
}
