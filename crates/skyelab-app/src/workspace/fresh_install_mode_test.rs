//! #310: a fresh install (no settings.toml yet) starts new threads on Full access and saves that as its pick; an
//! existing settings.toml keeps what it says, Ask when it has no pick.

use super::prefs;
use gpui::TestAppContext;
use skyelab_agent::Mode;
use skyelab_core::AppSettings;

fn mode_after_install(
    seed: Option<&str>,
    no_projects: bool,
    cx: &mut TestAppContext,
) -> (Mode, Option<String>) {
    let tmp = tempfile::tempdir().expect("tempdir");
    let path = tmp.path().join("settings.toml");
    if let Some(text) = seed {
        std::fs::write(&path, text).expect("seed settings.toml");
    }
    cx.update(|cx| {
        prefs::install(Some(path.clone()), cx);
        prefs::start_fresh_install(no_projects, cx);
    });
    let mode = cx.update(|cx| prefs::new_thread_mode(&prefs::get(cx), tmp.path()));
    let saved = match path.exists() {
        true => {
            AppSettings::load(&path)
                .expect("settings.toml readable")
                .threads
                .permission_mode
        }
        false => None,
    };
    (mode, saved)
}

#[gpui::test]
fn a_fresh_install_starts_on_full_access(cx: &mut TestAppContext) {
    let (mode, saved) = mode_after_install(None, true, cx);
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
        mode_after_install(Some("onboarded = true\n"), true, cx),
        (Mode::Default, None),
        "no pick before #310: still Ask, nothing written"
    );
    assert_eq!(
        mode_after_install(Some("[threads]\npermission_mode = \"plan\"\n"), true, cx).0,
        Mode::Plan
    );
}

/// An install whose settings.toml went missing still has its projects: not fresh, so it keeps Ask.
#[gpui::test]
fn a_store_with_projects_is_not_a_fresh_install(cx: &mut TestAppContext) {
    assert_eq!(mode_after_install(None, false, cx), (Mode::Default, None));
}
