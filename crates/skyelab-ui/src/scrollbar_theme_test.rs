//! Own UI kit, stage 8e, criterion 6: our theme holds the scrollbar colors gpui-component made of the same theme file,
//! with its fallbacks when a file leaves them out (theirs frozen in stage 8j-1, `tests/frozen/`).

use super::themes::{self, FAMILIES};
use gpui::TestAppContext;
use skyelab_core::{AppearanceSettings, ColorMode};

fn settings(theme: &str, mode: ColorMode) -> AppearanceSettings {
    AppearanceSettings {
        mode,
        theme: theme.into(),
        ui_font_size: 15,
        code_font_size: 12,
        ..Default::default()
    }
}

#[gpui::test]
fn our_scrollbar_colors_are_gpui_component_s(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        super::install_theme(cx).expect("every theme file loads");
    });
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for f in &FAMILIES {
        for mode in [ColorMode::Light, ColorMode::Dark] {
            cx.update(|cx| {
                themes::set(settings(f.key, mode), cx).detach();
                let ours = super::theme::Theme::global(cx).clone();
                for (what, o) in [
                    ("scrollbar", ours.scrollbar),
                    ("thumb", ours.scrollbar_thumb),
                    ("thumb hover", ours.scrollbar_thumb_hover),
                ] {
                    record.check(format!("{} {mode:?} {what}", f.key), format!("{o:?}"));
                }
            });
        }
    }
    record.finish();
}

#[gpui::test]
fn a_theme_without_scrollbar_colors_falls_back_as_gpui_component_does(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        super::install_theme(cx).expect("every theme file loads");
    });
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for dark in [false, true] {
        let mode = if dark {
            ColorMode::Dark
        } else {
            ColorMode::Light
        };
        let s = settings("skyelab", mode);
        let mut file: serde_json::Value =
            serde_json::from_str(themes::family("skyelab").json).expect("the bundled file is JSON");
        for t in file["themes"].as_array_mut().expect("a theme list") {
            let colors = t["colors"].as_object_mut().expect("a color map");
            colors.retain(|k, _| !k.starts_with("scrollbar"));
        }
        let ours =
            super::theme_load::resolve(&file.to_string(), dark, &s).expect("our loader reads it");
        // Track falls back to the background, thumb to the accent, hovered thumb to the thumb.
        record.check(
            format!("dark {dark}"),
            format!(
                "{:?} {:?} {:?}",
                ours.scrollbar, ours.scrollbar_thumb, ours.scrollbar_thumb_hover
            ),
        );
    }
    record.finish();
}
