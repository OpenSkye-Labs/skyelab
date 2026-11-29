//! Own UI kit, stage 2a (.agent/plans/2026-11-27-own-ui-kit-theme.md), criterion 1: for every family, mode and accent,
//! our theme holds what gpui-component made of the same theme file on its own (its `apply_config`; frozen in stage
//! 8j-1, `tests/frozen/`).

use super::themes::{self, ACCENTS, FAMILIES};
use gpui::TestAppContext;
use skyelab_core::{AppearanceSettings, ColorMode};

/// Checks each named field of `ours` against the record.
macro_rules! recorded {
    ($ours:expr, $what:expr, $record:expr; $($field:ident),* $(,)?) => {
        $(
            $record.check(
                format!("{} {}", $what, stringify!($field)),
                format!("{:?}", $ours.$field),
            );
        )*
    };
}

#[gpui::test]
fn our_theme_matches_gpui_components_for_every_choice(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        super::install_theme(cx).expect("every theme file loads");
    });
    let accents: Vec<Option<String>> = std::iter::once(None)
        .chain(ACCENTS.iter().map(|a| Some(a.key.to_string())))
        .collect();
    let mut checked = 0;
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for f in &FAMILIES {
        for accent in &accents {
            for mode in [ColorMode::Light, ColorMode::Dark] {
                cx.update(|cx| {
                    let s = AppearanceSettings {
                        mode,
                        theme: f.key.into(),
                        accent: accent.clone(),
                        ui_font_size: 15,
                        code_font_size: 12,
                        ..Default::default()
                    };
                    themes::set(s.clone(), cx).detach();
                    let dark = mode == ColorMode::Dark;
                    let ours = super::theme::Theme::global(cx);
                    let what = format!("{} {mode:?} accent {accent:?}", f.key);
                    recorded!(ours, what, record;
                        background, foreground, border, muted, muted_foreground, accent, accent_foreground,
                        primary, primary_foreground, primary_hover, primary_active,
                        secondary, secondary_foreground, secondary_hover, secondary_active,
                        danger, danger_foreground, danger_hover, danger_active, warning, success, info,
                        input, popover, popover_foreground, ring, selection, caret, overlay, link, tab_bar,
                        tab_active, tab_foreground, tab_active_foreground,
                        sidebar, sidebar_foreground, sidebar_accent, sidebar_accent_foreground, sidebar_border,
                        table_head, table_head_foreground, table_hover,
                        scrollbar, scrollbar_thumb, scrollbar_thumb_hover,
                        red, green, blue, yellow, magenta, cyan, chart_1, chart_2, chart_3, chart_4, chart_5,
                        font_size, mono_font_size, radius, radius_lg,
                    );
                    recorded!(ours, what, record; font_family, mono_font_family);
                    record.check(format!("{what} is_dark"), ours.is_dark().to_string());
                    let oh = &ours.highlight_theme;
                    record.check(format!("{what} highlight"), format!("{} {}", oh.name, oh.dark));
                    for name in super::highlight_theme::NAMES {
                        record.check(
                            format!("{what} highlight {name}"),
                            format!("{:?}", oh.style(name)),
                        );
                    }
                    assert_eq!(ours.is_dark(), dark, "{what}: the mode shown");
                    // The live gpui-component theme its remaining pieces read (until 8j-2 removes the bridge) holds
                    // the same colors and mode, and its own default code colors.
                    let live = gpui_component::Theme::global(cx);
                    let pairs = [
                        ("background", ours.background, live.background),
                        ("foreground", ours.foreground, live.foreground),
                        ("border", ours.border, live.border),
                        ("primary", ours.primary, live.primary),
                        ("danger_hover", ours.danger_hover, live.danger_hover),
                        ("sidebar_accent", ours.sidebar_accent, live.sidebar_accent),
                        ("tab_bar", ours.tab_bar, live.tab_bar),
                        ("selection", ours.selection, live.selection),
                        ("caret", ours.caret, live.caret),
                    ];
                    for (field, o, l) in pairs {
                        assert_eq!(o, l, "{what} {field}: ours and gpui-component's live theme");
                    }
                    assert_eq!(live.is_dark(), dark, "{what}: gpui-component's mode");
                    let default = if dark {
                        gpui_component::highlighter::HighlightTheme::default_dark()
                    } else {
                        gpui_component::highlighter::HighlightTheme::default_light()
                    };
                    assert!(
                        live.highlight_theme.style == default.style,
                        "{what}: gpui-component's live code colors are its defaults"
                    );
                });
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 14 * 7 * 2, "every family, accent and mode");
    record.finish();
}
