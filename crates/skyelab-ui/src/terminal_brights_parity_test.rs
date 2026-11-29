//! Stage 8i: the terminal's fallback bright colors (skyelab-terminal's `Palette`, when a theme has no `terminal.ansi`)
//! are each base color at 80% over the background, which is what gpui-component's `*_light` hold, for every family,
//! mode and accent. gpui-component's theme stays this test's reference until 8j.

use super::themes::{self, ACCENTS, FAMILIES};
use gpui::{Hsla, TestAppContext};
use skyelab_core::{AppearanceSettings, ColorMode};

#[gpui::test]
fn the_terminal_brights_rule_matches_gpui_components(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        super::install_theme(cx).expect("every theme file loads");
    });
    let accents: Vec<Option<String>> = std::iter::once(None)
        .chain(ACCENTS.iter().map(|a| Some(a.key.to_string())))
        .collect();
    let mut bad = Vec::new();
    let mut checked = 0;
    for f in &FAMILIES {
        for accent in &accents {
            for mode in [ColorMode::Light, ColorMode::Dark] {
                cx.update(|cx| {
                    let s = AppearanceSettings {
                        mode,
                        theme: f.key.into(),
                        accent: accent.clone(),
                        ..Default::default()
                    };
                    themes::set(s, cx).detach();
                    let ours = super::theme::Theme::global(cx);
                    let live = gpui_component::Theme::global(cx);
                    let light = |c: Hsla| ours.background.blend(c.opacity(0.8));
                    for (name, base, theirs) in [
                        ("red", ours.red, live.red_light),
                        ("green", ours.green, live.green_light),
                        ("blue", ours.blue, live.blue_light),
                        ("yellow", ours.yellow, live.yellow_light),
                        ("magenta", ours.magenta, live.magenta_light),
                        ("cyan", ours.cyan, live.cyan_light),
                    ] {
                        if light(base) != theirs {
                            bad.push(format!(
                                "{} {mode:?} {accent:?} {name}_light: ours {:?}, gpui-component {theirs:?}",
                                f.key,
                                light(base)
                            ));
                        }
                    }
                    checked += 1;
                });
            }
        }
    }
    assert!(checked > 20, "every choice was checked");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
