//! Own UI kit, stage 8e, criterion 6: our theme holds the scrollbar colors gpui-component made of the same theme file,
//! with its fallbacks when a file leaves them out.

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

/// gpui-component's reading of a theme object, the way its own `apply_config` resolves it.
fn theirs(theme: serde_json::Value, cx: &gpui::App) -> gpui_component::Theme {
    let config: gpui_component::ThemeConfig =
        serde_json::from_value(theme).expect("gpui-component reads the theme");
    let mut t = gpui_component::Theme::global(cx).clone();
    t.apply_config(&std::rc::Rc::new(config));
    t
}

#[gpui::test]
fn our_scrollbar_colors_are_gpui_component_s(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        super::install_theme(cx).expect("every theme file loads");
    });
    let mut bad = Vec::new();
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for f in &FAMILIES {
        for mode in [ColorMode::Light, ColorMode::Dark] {
            cx.update(|cx| {
                let s = settings(f.key, mode);
                themes::set(s.clone(), cx).detach();
                let dark = mode == ColorMode::Dark;
                let ours = super::theme::Theme::global(cx).clone();
                let t = theirs(themes::adjusted(f.key, &s, dark), cx);
                for (what, o, t) in [
                    ("scrollbar", ours.scrollbar, t.scrollbar),
                    ("thumb", ours.scrollbar_thumb, t.scrollbar_thumb),
                    (
                        "thumb hover",
                        ours.scrollbar_thumb_hover,
                        t.scrollbar_thumb_hover,
                    ),
                ] {
                    record.check(format!("{} {mode:?} {what}", f.key), format!("{t:?}"));
                    if o != t {
                        bad.push(format!(
                            "{} {mode:?} {what}: ours {o:?}, theirs {t:?}",
                            f.key
                        ));
                    }
                }
            });
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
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
        let json = file.to_string();
        let ours = super::theme_load::resolve(&json, dark, &s).expect("our loader reads it");
        let mut picked = super::theme_load::pick(&file, dark)
            .expect("the mode")
            .clone();
        themes::adjust(&mut picked, &s, dark);
        cx.update(|cx| {
            let t = theirs(picked, cx);
            record.check(
                format!("dark {dark}"),
                format!(
                    "{:?} {:?} {:?}",
                    t.scrollbar, t.scrollbar_thumb, t.scrollbar_thumb_hover
                ),
            );
            assert_eq!(
                ours.scrollbar, t.scrollbar,
                "dark {dark}: track falls back to the background"
            );
            assert_eq!(
                ours.scrollbar_thumb, t.scrollbar_thumb,
                "dark {dark}: thumb falls back to the accent"
            );
            assert_eq!(
                ours.scrollbar_thumb_hover, t.scrollbar_thumb_hover,
                "dark {dark}: hovered thumb falls back to the thumb"
            );
        });
    }
    record.finish();
}
