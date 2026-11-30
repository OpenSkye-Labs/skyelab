//! Acceptance (#57): a disabled `ui::Button` is clearly dimmed in every theme, accent and mode, for every variant,
//! while its label stays readable. GPUI fades each painted primitive on its own, so a fade dims a filled button's
//! label and fill together and leaves its contrast as it was: the disabled look is its own colors, checked here.

use super::button::{Colors, Variant, colors, disabled_colors};
use super::theme_load::resolve;
use super::themes::{ACCENTS, FAMILIES, ratio};
use gpui::{Hsla, Rgba};
use skyelab_core::AppearanceSettings;

/// Readable: the WCAG floor for large text and UI parts. Disabled controls are exempt from 4.5:1, not from being read.
const READABLE: f32 = 3.0;
/// Dimmed: the label's contrast on its fill falls to at most this share of the enabled one...
const DIMMER: f32 = 0.8;
/// ...or the fill itself changes this much against the enabled fill (a filled button greys out).
const FILL_CHANGE: f32 = 1.5;

const VARIANTS: [Variant; 6] = [
    Variant::Primary,
    Variant::Secondary,
    Variant::Ghost,
    Variant::Outline,
    Variant::Danger,
    Variant::Warning,
];

fn over(fg: Hsla, bg: Hsla) -> Hsla {
    let (f, b) = (Rgba::from(fg), Rgba::from(bg));
    let a = f.a;
    Rgba {
        r: f.r * a + b.r * (1. - a),
        g: f.g * a + b.g * (1. - a),
        b: f.b * a + b.b * (1. - a),
        a: 1.,
    }
    .into()
}

/// The fill as drawn on `surface`, and the label's and icon's contrast on it.
fn drawn(c: &Colors, surface: Hsla) -> (Hsla, f32, f32) {
    let fill = over(c.bg, surface);
    (fill, ratio(over(c.fg, fill), fill), ratio(over(c.icon, fill), fill))
}

#[test]
fn every_disabled_variant_is_dimmed_and_readable() {
    let mut bad = Vec::new();
    let accents = std::iter::once(None).chain(ACCENTS.iter().map(|a| Some(a.key.to_owned())));
    for f in &FAMILIES {
        for accent in accents.clone() {
            for dark in [false, true] {
                let s = AppearanceSettings {
                    accent: accent.clone(),
                    ..Default::default()
                };
                let t = resolve(f.json, dark, &s).expect("theme loads");
                for v in VARIANTS {
                    let (on, off) = (colors(v, false, &t), disabled_colors(v, &t));
                    let name = format!("{} {} {accent:?} {v:?}", f.label, if dark { "dark" } else { "light" });
                    if off.hover != off.bg || off.active != off.bg {
                        bad.push(format!("{name}: a disabled button changes on hover or press"));
                    }
                    for (surface, bg) in [("background", t.background), ("popover", t.popover), ("sidebar", t.sidebar)] {
                        let (on_fill, on_label, on_icon) = drawn(&on, bg);
                        let (off_fill, off_label, off_icon) = drawn(&off, bg);
                        if off_label < READABLE || off_icon < READABLE {
                            bad.push(format!(
                                "{name} on {surface}: label {off_label:.2} / icon {off_icon:.2} < {READABLE}"
                            ));
                        }
                        // An outline that keeps its full border still reads as a live control.
                        let (on_edge, off_edge) = (over(on.border, bg), over(off.border, bg));
                        if on.border.a > 0. && ratio(off_edge, bg) > ratio(on_edge, bg) {
                            bad.push(format!("{name} on {surface}: the disabled border is stronger"));
                        }
                        let greyed = ratio(on_fill, off_fill) >= FILL_CHANGE;
                        if !greyed && (off_label > on_label * DIMMER || off_icon > on_icon * DIMMER) {
                            bad.push(format!(
                                "{name} on {surface}: not dimmed (label {on_label:.2} -> {off_label:.2}, icon {on_icon:.2} -> {off_icon:.2}, fill change {:.2})",
                                ratio(on_fill, off_fill)
                            ));
                        }
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} failures:\n{}", bad.len(), bad.join("\n"));
}
