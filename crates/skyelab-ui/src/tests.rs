use super::{Status, account_color, ago, folder_path, short_path};
use crate::{ActiveTheme as _, Theme};
use gpui::TestAppContext;
use std::path::Path;

/// The real default theme (`Theme::default()` has every color zeroed).
fn theme(cx: &mut TestAppContext) -> Theme {
    cx.update(|cx| {
        cx.theme().clone()
    })
}

#[gpui::test]
fn account_color_is_stable_and_never_danger(cx: &mut TestAppContext) {
    let t = theme(cx);
    // Pinned: FNV-1a("work") picks the same palette slot in every session and on every OS.
    assert_eq!(
        account_color(&t, "work"),
        super::account_palette(&t)[super::fnv1a("work") as usize % 5]
    );
    assert_eq!(super::fnv1a("work"), 0x7058edf6366825c0);
    assert_eq!(
        super::fnv1a(""),
        0xcbf2_9ce4_8422_2325,
        "FNV-1a 64 offset basis"
    );
    assert_eq!(super::fnv1a("a"), 0xaf63_dc4c_8601_ec8c, "FNV-1a 64 of 'a'");
    let ids = [
        "work",
        "personal",
        "codex-lab",
        "client-a",
        "client-b",
        "oss",
        "acme",
        "home",
    ];
    let colors: Vec<_> = ids.iter().map(|id| account_color(&t, id)).collect();
    for c in &colors {
        assert_ne!(*c, t.danger, "an account never reads as an error");
        assert_ne!(*c, t.red);
    }
    let distinct = colors
        .iter()
        .enumerate()
        .filter(|(i, c)| !colors[..*i].contains(c))
        .count();
    assert!(
        distinct > 2,
        "ids spread over the palette, got {distinct} colors"
    );
}

#[test]
fn monogram_initials_read_as_t3s() {
    use crate::monogram::initials;
    assert_eq!(initials("dice-app"), "DA", "two words: their first letters");
    assert_eq!(initials("old mta tools"), "OM", "only the first two words");
    assert_eq!(initials("skyelab"), "SB", "one word: its first and last letters");
    assert_eq!(initials("x"), "X", "one letter stays one");
    assert_eq!(initials("éclair"), "ÉR");
    assert_eq!(initials("--"), "·", "nothing to read");
    assert_eq!(initials("ßeta"), "SA", "a letter that uppercases to two keeps one");
    assert_eq!(initials("ﬁle-app").chars().count(), 2);
}

#[gpui::test]
fn project_color_is_stable_per_name_and_never_red(cx: &mut TestAppContext) {
    use crate::monogram::{project_color, project_palette};
    let t = theme(cx);
    // Pinned: FNV-1a picks the same slot for a name in every session and on every OS.
    assert_eq!(project_color(&t, "work"), project_palette(&t)[6]);
    assert_eq!(project_color(&t, "demo"), project_color(&t, "demo"));
    let names = ["demo", "other", "dice-app", "skyelab", "wayfinder", "notes", "api", "web"];
    let colors: Vec<_> = names.iter().map(|n| project_color(&t, n)).collect();
    for c in &colors {
        assert_ne!(*c, t.red, "a project never reads as an error");
        assert_ne!(*c, t.danger);
    }
    let distinct = colors
        .iter()
        .enumerate()
        .filter(|(i, c)| !colors[..*i].contains(c))
        .count();
    assert!(distinct > 3, "names spread over the palette, got {distinct} colors");
}

#[test]
fn ago_formats() {
    let now = 1_000_000_000_000;
    let (s, m, h, d) = (1000, 60_000, 3_600_000, 86_400_000);
    assert_eq!(ago(now, now), "now");
    assert_eq!(
        ago(now, now + 5 * s),
        "now",
        "a clock skew into the future is now"
    );
    assert_eq!(ago(now, now - 59 * s), "now");
    assert_eq!(ago(now, now - 3 * m), "3m");
    assert_eq!(ago(now, now - 2 * h), "2h");
    assert_eq!(ago(now, now - 5 * d), "5d");
    assert_eq!(ago(now, now - 20 * d), "2w");
    assert_eq!(ago(now, now - 400 * d), "1y");
}

#[gpui::test]
fn status_parse_covers_store_values(cx: &mut TestAppContext) {
    for (raw, want) in [
        ("starting", Status::Starting),
        ("running", Status::Running),
        ("idle", Status::Idle),
        ("done", Status::Idle),
        ("stopped", Status::Stopped),
        ("exited", Status::Stopped),
        ("interrupted", Status::Interrupted),
        ("failed", Status::Failed),
        ("something-new", Status::Unknown),
    ] {
        assert_eq!(Status::parse(raw), want, "{raw}");
    }
    let t = theme(cx);
    assert_eq!(Status::Failed.color(&t), t.danger);
    assert_eq!(Status::Stale.color(&t), t.warning);
    assert_eq!(Status::Running.color(&t), t.info);
}

#[test]
fn short_path_abbreviates_home_only_on_a_component_boundary() {
    let home = Path::new("/home/dev");
    assert_eq!(
        short_path(Path::new("/home/dev/code/app"), Some(home)),
        "~/code/app"
    );
    assert_eq!(short_path(Path::new("/home/dev"), Some(home)), "~");
    assert_eq!(
        short_path(Path::new("/home/devops/app"), Some(home)),
        "/home/devops/app"
    );
    assert_eq!(short_path(Path::new("/srv/app"), None), "/srv/app");
}

#[test]
fn folder_path_is_relative_inside_the_folder_and_short_outside() {
    let (root, home) = (Path::new("/tmp/work/app"), Some(Path::new("/Users/dev")));
    let at = |p| folder_path(p, Some(root), home);
    assert_eq!(at("/tmp/work/app/src/calc.py"), "src/calc.py");
    // macOS reports /tmp as /private/tmp on one side only.
    assert_eq!(at("/private/tmp/work/app/calc.py"), "calc.py");
    assert_eq!(
        folder_path(
            "/tmp/work/app/x.rs",
            Some(Path::new("/private/tmp/work/app")),
            home
        ),
        "x.rs"
    );
    assert_eq!(
        at("/tmp/work/application/x.rs"),
        "/tmp/work/application/x.rs"
    );
    assert_eq!(at("/Users/dev/notes.md"), "~/notes.md");
    assert_eq!(at("/tmp/work/app"), "/tmp/work/app");
    assert_eq!(folder_path("/srv/a.rs", None, None), "/srv/a.rs");
    // A path that climbs out is never shown as one inside the folder.
    assert_eq!(
        at("/tmp/work/app/src/../../../../Users/dev/.ssh/id"),
        "/tmp/work/app/src/../../../../Users/dev/.ssh/id"
    );
}

/// Windows paths as agents report them: either slash, any drive-letter case, the folder canonicalized to `\\?\…`.
#[test]
fn folder_path_reads_windows_paths() {
    let home = Some(Path::new(r"C:\Users\dev"));
    let at = |p, root| super::folder_path_on(p, Some(root), home, true);
    assert_eq!(at(r"C:\repo\src\a.rs", r"C:\repo"), "src/a.rs");
    assert_eq!(at("c:/repo/src/a.rs", r"C:\repo"), "src/a.rs");
    assert_eq!(at(r"C:\Repo\src\a.rs", r"\\?\c:\repo"), "src/a.rs");
    assert_eq!(at(r"\\srv\share\repo\a.rs", r"\\?\UNC\srv\share\repo"), "a.rs");
    assert_eq!(at(r"C:\repo\.\src\a.rs", r"C:\repo\"), "src/a.rs");
    for whole in [
        r"C:\repository\a.rs",
        r"D:\repo\a.rs",
        r"C:\repo\src\..\..\x\id",
        r"C:repo\a.rs",
        r"\\srv\other\repo\a.rs",
    ] {
        assert_eq!(at(whole, r"C:\repo"), whole, "{whole}");
    }
    assert_eq!(at(r"C:\repo", r"C:\repo"), r"C:\repo");
    // By Unix rules a Windows path is relative, so never inside the folder.
    assert_eq!(
        super::folder_path_on(r"C:\repo\a.rs", Some(r"C:\repo"), None, false),
        r"C:\repo\a.rs"
    );
}

#[gpui::test]
fn skyelab_theme_installs_for_both_modes(cx: &mut TestAppContext) {
    let (light, dark) = cx.update(|cx| {
        super::install_theme(cx).expect("skyelab.json parses and names both themes");
        crate::themes::set(
            skyelab_core::AppearanceSettings {
                mode: skyelab_core::ColorMode::Light,
                ..crate::themes::get(cx)
            },
            cx,
        )
        .detach();
        let light = cx.theme().clone();
        crate::themes::set(
            skyelab_core::AppearanceSettings {
                mode: skyelab_core::ColorMode::Dark,
                ..crate::themes::get(cx)
            },
            cx,
        )
        .detach();
        (light, cx.theme().clone())
    });
    assert_eq!(light.highlight_theme.name, "SkyeLab Light");
    assert_eq!(dark.highlight_theme.name, "SkyeLab Dark");
    // Porcelain by day, midnight slate by night.
    assert!(
        light.background.l > 0.96,
        "light canvas {:?}",
        light.background
    );
    assert!(dark.background.l < 0.1, "dark canvas {:?}", dark.background);
    assert_ne!(
        light.sidebar, light.background,
        "the sidebar is one step off the canvas"
    );
    // Every dialog's backdrop. Dark: the canvas, dense enough to push the page back without a blur. Light: a soft
    // wash of the theme's ink, so a dialog's edge stands off the window (a canvas veil blended into it, #254).
    assert!(dark.overlay.a >= 0.7, "overlay {:?}", dark.overlay);
    assert!(
        (dark.overlay.l - dark.background.l).abs() < 0.01,
        "the dark overlay is the canvas color"
    );
    assert!(
        light.overlay.l < 0.2 && (0.15..=0.35).contains(&light.overlay.a),
        "the light overlay is a soft dark wash: {:?}",
        light.overlay
    );
}

#[test]
fn configured_accounts_get_distinct_colors_in_any_order() {
    // "work" and "codex-lab" share a hash slot; configured together they must not share a color.
    assert_eq!(super::fnv1a("work") % 5, super::fnv1a("codex-lab") % 5);
    let a = super::account_slots(["work", "codex-lab", "personal"]);
    let b = super::account_slots(["personal", "codex-lab", "work"]);
    assert_eq!(a, b, "the order in accounts.toml doesn't matter");
    assert_ne!(a["work"], a["codex-lab"]);
    let many: Vec<String> = (0..12).map(|i| format!("acct-{i}")).collect();
    let slots = super::account_slots(many.iter().map(String::as_str));
    for chunk in 0..5 {
        assert!(
            slots.values().any(|s| *s == chunk),
            "every color used before any repeats"
        );
    }
}

#[test]
fn escape_reads_as_esc_not_the_refresh_like_glyph() {
    let kbd = |s: &'static str| {
        super::Kbd::new(gpui::Keystroke::parse(s).expect("valid keystroke")).label()
    };
    assert_eq!(kbd("escape"), "Esc");
    assert!(
        kbd("shift-escape").ends_with("Esc"),
        "{}",
        kbd("shift-escape")
    );
    assert!(!kbd("cmd-k").contains("Esc"));
}
