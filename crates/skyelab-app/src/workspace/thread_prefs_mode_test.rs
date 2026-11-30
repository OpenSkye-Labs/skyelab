//! Acceptance (#126): with no permission pick in Settings (app or project), a new thread starts on Ask, never
//! silently on Full access; an explicit pick, Full access included, still applies.

use super::prefs::new_thread_mode;
use skyelab_agent::Mode;
use skyelab_core::ThreadSettings;
use std::path::Path;

#[test]
fn unset_mode_is_ask() {
    let dir = Path::new("/work/alpha");
    assert_eq!(
        new_thread_mode(&ThreadSettings::default(), dir),
        Mode::Default
    );
    for (pick, mode) in [
        ("bypass", Mode::Bypass),
        ("plan", Mode::Plan),
        ("default", Mode::Default),
    ] {
        let s = ThreadSettings {
            permission_mode: Some(pick.into()),
            ..Default::default()
        };
        assert_eq!(
            new_thread_mode(&s, dir),
            mode,
            "an explicit {pick} pick applies"
        );
    }
}
