//! A [`super::Button`] variant's colors over theme fields: where a variant's look changes.

use crate::Theme;
use gpui::Hsla;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Variant {
    /// The one main action of a surface: Send, Save, Create.
    Primary,
    /// A quieter filled action beside a primary one.
    Secondary,
    /// Toolbar and row actions: no box until hovered.
    Ghost,
    /// A standalone neutral action: Cancel, Choose…, Log in.
    #[default]
    Outline,
    /// Destroys or ends something: Delete, Force stop, Discard.
    Danger,
    /// Asks you to look again before going on (T3's `warning-outline`): Re-confirm.
    Warning,
}

/// One variant's colors over theme fields. Geometry comes from [`crate::Size`]; this is where a variant's colors change.
pub struct Colors {
    pub bg: Hsla,
    pub hover: Hsla,
    pub active: Hsla,
    pub fg: Hsla,
    pub icon: Hsla,
    pub border: Hsla,
}

/// A disabled button's colors: no hover or press change and no fade. Filled variants grey out to the muted fill, and
/// the label and icon take the faintest ink still 3:1 on any fill a disabled button draws (`disabled_look_test`).
pub fn disabled_colors(variant: Variant, theme: &Theme) -> Colors {
    let clear = gpui::transparent_black();
    let outline = colors(Variant::Outline, false, theme).bg;
    let (bg, border) = match variant {
        Variant::Ghost => (clear, clear),
        Variant::Outline => (outline, theme.border),
        _ => (theme.muted, clear),
    };
    let ink = disabled_ink(theme, bg);
    Colors {
        bg,
        hover: bg,
        active: bg,
        fg: ink,
        icon: ink,
        border,
    }
}

/// The muted ink eased toward the background as far as it stays readable on `fill` over each surface.
fn disabled_ink(theme: &Theme, fill: Hsla) -> Hsla {
    const READABLE: f32 = 3.01;
    let under = [theme.background, theme.popover, theme.sidebar].map(|s| over(fill, s));
    let mut ink = theme.muted_foreground;
    for step in 1..=40 {
        let next = crate::color::mix_oklab(
            theme.muted_foreground,
            theme.background,
            1. - step as f32 * 0.0125,
        );
        if under
            .iter()
            .any(|&b| crate::themes::ratio(over(next, b), b) < READABLE)
        {
            break;
        }
        ink = next;
    }
    ink
}

fn over(fg: Hsla, bg: Hsla) -> Hsla {
    let (f, b) = (gpui::Rgba::from(fg), gpui::Rgba::from(bg));
    let a = f.a;
    gpui::Rgba {
        r: f.r * a + b.r * (1. - a),
        g: f.g * a + b.g * (1. - a),
        b: f.b * a + b.b * (1. - a),
        a: 1.,
    }
    .into()
}

pub fn colors(variant: Variant, selected: bool, theme: &Theme) -> Colors {
    let clear = gpui::transparent_black();
    let c = match variant {
        Variant::Primary => Colors {
            bg: theme.primary,
            hover: theme.primary_hover,
            active: theme.primary_active,
            fg: theme.primary_foreground,
            icon: theme.primary_foreground,
            border: theme.primary,
        },
        Variant::Secondary => Colors {
            bg: theme.secondary,
            hover: theme.secondary_hover,
            active: theme.secondary_active,
            fg: theme.secondary_foreground,
            icon: theme.secondary_foreground,
            border: clear,
        },
        Variant::Ghost => Colors {
            bg: clear,
            hover: theme.accent,
            active: theme.accent,
            fg: theme.foreground,
            icon: theme.muted_foreground,
            border: clear,
        },
        Variant::Outline => Colors {
            bg: if theme.is_dark() {
                theme.input.opacity(0.32)
            } else {
                theme.popover
            },
            hover: if theme.is_dark() {
                theme.input.opacity(0.64)
            } else {
                theme.accent.opacity(0.5)
            },
            active: theme.accent,
            fg: theme.foreground,
            icon: theme.muted_foreground,
            border: theme.input,
        },
        Variant::Danger => Colors {
            bg: theme.danger,
            hover: theme.danger_hover,
            active: theme.danger_active,
            fg: theme.danger_foreground,
            icon: theme.danger_foreground,
            border: theme.danger,
        },
        Variant::Warning => Colors {
            bg: theme
                .warning
                .opacity(if theme.is_dark() { 0.16 } else { 0.08 }),
            hover: theme
                .warning
                .opacity(if theme.is_dark() { 0.24 } else { 0.16 }),
            active: theme.warning.opacity(0.24),
            fg: crate::ink(theme, theme.warning),
            icon: crate::ink(theme, theme.warning),
            border: theme.warning.opacity(0.32),
        },
    };
    // Selected (a toggle that is on, a trigger whose menu is open): the hover fill held, like T3's `data-pressed`.
    if selected {
        Colors {
            bg: c.hover,
            icon: c.fg,
            ..c
        }
    } else {
        c
    }
}
