//! #95, extending #96's `disabled_look_test` past buttons: a disabled `Switch`, `Checkbox` or text field reads as off
//! in every theme family, accent and mode, on every surface, with its label and text still readable. GPUI fades each
//! painted piece alone, so a fade keeps a disabled on-switch's accent and a field's text as they were: the disabled
//! look is its own colors, and the controls paint only those (checked from their source here).

use super::color::{chroma, over};
use super::control_colors::{ToggleKind, field_colors, toggle_colors};
use super::theme::Theme;
use super::theme_load::resolve;
use super::themes::{ACCENTS, FAMILIES, ratio};
use gpui::Hsla;
use skyelab_core::AppearanceSettings;

/// WCAG exempts disabled controls; we keep their text and marks at its 3:1 floor anyway.
const READABLE: f32 = 3.0;
/// Dimmed: the label's or text's contrast falls to at most this share of the enabled one.
const DIMMER: f32 = 0.8;
/// Grey: a disabled control is no more colorful than the theme's own greys, plus this much.
const GREY_SLACK: f32 = 0.02;

/// Every theme family × (no accent + each accent) × light and dark, named.
fn themes() -> Vec<(String, Theme)> {
    let mut out = Vec::new();
    let accents = std::iter::once(None).chain(ACCENTS.iter().map(|a| Some(a.key.to_owned())));
    for f in &FAMILIES {
        for accent in accents.clone() {
            for dark in [false, true] {
                let s = AppearanceSettings {
                    accent: accent.clone(),
                    ..Default::default()
                };
                let t = resolve(f.json, dark, &s).expect("theme loads");
                let mode = if dark { "dark" } else { "light" };
                out.push((format!("{} {mode} {accent:?}", f.label), t));
            }
        }
    }
    out
}

fn surfaces(t: &Theme) -> [(&'static str, Hsla); 3] {
    [("background", t.background), ("popover", t.popover), ("sidebar", t.sidebar)]
}

/// The most colorful of the theme's greys as drawn on `s`.
fn grey_chroma(t: &Theme, s: Hsla) -> f32 {
    [t.muted, t.muted_foreground, t.input, t.border, s]
        .map(|c| chroma(over(c, s)))
        .into_iter()
        .fold(0., f32::max)
}

#[test]
fn every_disabled_toggle_is_grey_and_readable() {
    let mut bad = Vec::new();
    for (name, t) in themes() {
        for kind in [ToggleKind::Switch, ToggleKind::Checkbox] {
            for checked in [false, true] {
                let (on, off) = (toggle_colors(kind, checked, false, &t), toggle_colors(kind, checked, true, &t));
                let name = format!("{name} {kind:?} checked={checked}");
                for (surface, s) in surfaces(&t) {
                    let (on_label, off_label) = (ratio(over(on.label, s), s), ratio(over(off.label, s), s));
                    if off_label < READABLE {
                        bad.push(format!("{name} on {surface}: label {off_label:.2} < {READABLE}"));
                    }
                    if off_label > on_label * DIMMER {
                        bad.push(format!("{name} on {surface}: label not dimmed ({on_label:.2} -> {off_label:.2})"));
                    }
                    let fill = over(off.fill, s);
                    let grey = grey_chroma(&t, s) + GREY_SLACK;
                    for (part, c) in [("fill", fill), ("border", over(off.border, s)), ("mark", over(off.mark, fill))] {
                        if chroma(c) > grey {
                            bad.push(format!("{name} on {surface}: the {part} keeps a color ({:.3} > {grey:.3})", chroma(c)));
                        }
                    }
                    if checked {
                        let mark = ratio(over(off.mark, fill), fill);
                        if mark < READABLE {
                            bad.push(format!("{name} on {surface}: on/off unreadable, mark {mark:.2} < {READABLE}"));
                        }
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} failures:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn every_disabled_field_is_dim_and_readable() {
    let mut bad = Vec::new();
    for (name, t) in themes() {
        for framed in [true, false] {
            let (on, off) = (field_colors(framed, false, &t), field_colors(framed, true, &t));
            let name = format!("{name} framed={framed}");
            for (surface, s) in surfaces(&t) {
                let (on_bg, off_bg) = (over(on.bg, s), over(off.bg, s));
                let (on_text, off_text) = (ratio(over(on.text, on_bg), on_bg), ratio(over(off.text, off_bg), off_bg));
                let off_hint = ratio(over(off.placeholder, off_bg), off_bg);
                if off_text < READABLE || off_hint < READABLE {
                    bad.push(format!("{name} on {surface}: text {off_text:.2} / placeholder {off_hint:.2} < {READABLE}"));
                }
                if off_text > on_text * DIMMER {
                    bad.push(format!("{name} on {surface}: text not dimmed ({on_text:.2} -> {off_text:.2})"));
                }
                if framed && ratio(over(off.border, s), s) > ratio(over(on.border, s), s) {
                    bad.push(format!("{name} on {surface}: the disabled border is stronger"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} failures:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn no_disabled_fade_left() {
    let files = [
        ("toggle.rs", include_str!("toggle.rs")),
        ("text_field.rs", include_str!("text_field.rs")),
        ("text_input.rs", include_str!("text_input.rs")),
        ("text_input_element.rs", include_str!("text_input_element.rs")),
        ("text_area_element.rs", include_str!("text_area_element.rs")),
        ("lib.rs", include_str!("lib.rs")),
    ];
    let mut bad = Vec::new();
    for (file, src) in files {
        for fade in ["DISABLED_OPACITY", "DISABLED_TEXT"] {
            if src.contains(fade) {
                bad.push(format!("{file} still names {fade}"));
            }
        }
    }
    let toggle = files[0].1;
    if toggle.contains(".opacity(") {
        bad.push("toggle.rs fades something".into());
    }
    if !toggle.contains("toggle_colors(") {
        bad.push("toggle.rs does not paint with toggle_colors".into());
    }
    for color in ["theme.primary", "theme.input", "theme.foreground", "theme.background"] {
        if toggle.contains(color) {
            bad.push(format!("toggle.rs paints {color} itself, not through toggle_colors"));
        }
    }
    for (file, src) in &files[1..5] {
        if *file != "text_input.rs" && !src.contains("field_colors(") {
            bad.push(format!("{file} does not paint with field_colors"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The enabled look is what main drew (toggle.rs and text_field.rs before #95), so every caller that never disables
/// a control draws exactly as before.
#[test]
fn enabled_colors_are_unchanged() {
    for (name, t) in themes() {
        let sw = |on| toggle_colors(ToggleKind::Switch, on, false, &t);
        let cb = |on| toggle_colors(ToggleKind::Checkbox, on, false, &t);
        let field_bg = if t.is_dark() { t.input.opacity(0.32) } else { t.background };
        let checks = [
            ("switch on track", sw(true).fill, t.primary),
            ("switch on thumb", sw(true).mark, t.primary_foreground),
            ("switch off track", sw(false).fill, t.input),
            ("switch off thumb", sw(false).mark, t.background),
            ("checkbox on fill", cb(true).fill, t.primary),
            ("checkbox on border", cb(true).border, t.primary),
            ("checkbox on check", cb(true).mark, t.primary_foreground),
            ("checkbox off fill", cb(false).fill, t.background),
            ("checkbox off border", cb(false).border, t.input),
            ("label", sw(false).label, t.foreground),
            ("field fill", field_colors(true, false, &t).bg, field_bg),
            ("field border", field_colors(true, false, &t).border, t.input),
            ("field text", field_colors(true, false, &t).text, t.foreground),
            ("field placeholder", field_colors(true, false, &t).placeholder, t.muted_foreground),
            ("bare text", field_colors(false, false, &t).text, t.foreground),
        ];
        for (part, got, want) in checks {
            assert_eq!(got, want, "{name}: the enabled {part} changed");
        }
    }
}
