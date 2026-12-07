//! #310: a fresh install (no settings.toml yet) starts new threads on Full access and saves that as its pick; an
//! existing settings.toml keeps what it says, Ask when it has no pick.

use super::prefs;
use gpui::TestAppContext;
use skyelab_agent::Mode;
use skyelab_core::AppSettings;

fn mode_after_install(seed: Option<&str>, cx: &mut TestAppContext) -> (Mode, Option<String>) {
    let tmp = tempfile::tempdir().expect("tempdir");
    let path = tmp.path().join("settings.toml");
    if let Some(text) = seed {
        std::fs::write(&path, text).expect("seed settings.toml");
    }
    cx.update(|cx| prefs::install(Some(path.clone()), cx));
    let mode = cx.update(|cx| prefs::new_thread_mode(&prefs::get(cx), tmp.path()));
    let saved = AppSettings::load(&path)
        .expect("settings.toml readable")
        .threads
        .permission_mode;
    (mode, saved)
}

#[gpui::test]
fn a_fresh_install_starts_on_full_access(cx: &mut TestAppContext) {
    let (mode, saved) = mode_after_install(None, cx);
    assert_eq!(mode, Mode::Bypass);
    assert_eq!(
        saved.as_deref(),
        Some("bypass"),
        "saved, so the next launch keeps it"
    );
}

#[gpui::test]
fn an_existing_install_keeps_its_choice(cx: &mut TestAppContext) {
    assert_eq!(
        mode_after_install(Some("onboarded = true\n"), cx),
        (Mode::Default, None),
        "no pick before #310: still Ask, nothing written"
    );
    assert_eq!(
        mode_after_install(Some("[threads]\npermission_mode = \"plan\"\n"), cx).0,
        Mode::Plan
    );
}
