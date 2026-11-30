//! The colors a `Switch`, `Checkbox` and text field paint, enabled and disabled. Disabled is its own colors, never a
//! fade: GPUI's `.opacity` fades each painted piece alone, so a faded control keeps the contrast between its parts
//! (`disabled_look_controls_test`).

use crate::theme::Theme;
use gpui::Hsla;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ToggleKind {
    Switch,
    Checkbox,
}

/// A switch's track or a checkbox's box (`fill`, `border`), its thumb or check (`mark`), and its label.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ToggleColors {
    pub fill: Hsla,
    pub border: Hsla,
    pub mark: Hsla,
    pub label: Hsla,
}

/// A field's fill and border (clear when bare), its text and its placeholder.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FieldColors {
    pub bg: Hsla,
    pub border: Hsla,
    pub text: Hsla,
    pub placeholder: Hsla,
}

pub(crate) fn toggle_colors(
    kind: ToggleKind,
    checked: bool,
    disabled: bool,
    t: &Theme,
) -> ToggleColors {
    let c = match (kind, checked) {
        (_, true) => ToggleColors {
            fill: t.primary,
            border: t.primary,
            mark: t.primary_foreground,
            label: t.foreground,
        },
        (ToggleKind::Switch, false) => ToggleColors {
            fill: t.input,
            border: t.input,
            mark: t.background,
            label: t.foreground,
        },
        (ToggleKind::Checkbox, false) => ToggleColors {
            fill: t.background,
            border: t.input,
            mark: t.background,
            label: t.foreground,
        },
    };
    if !disabled {
        return c;
    }
    // Grey, like a disabled filled button: an on control's fill takes the dim label ink, so its background-colored
    // thumb or check still reads at 3:1 against it; an off one takes the muted fill.
    let ink = faintest_readable_ink(t, gpui::transparent_black());
    let (fill, border) = if checked {
        (ink, ink)
    } else if kind == ToggleKind::Switch {
        (t.muted, t.muted)
    } else {
        (t.muted, t.border)
    };
    ToggleColors {
        fill,
        border,
        mark: t.background,
        label: ink,
    }
}

pub(crate) fn field_colors(framed: bool, disabled: bool, t: &Theme) -> FieldColors {
    let clear = gpui::transparent_black();
    let c = FieldColors {
        bg: match () {
            _ if !framed => clear,
            _ if t.is_dark() => t.input.opacity(0.32),
            _ => t.background,
        },
        border: if framed { t.input } else { clear },
        text: t.foreground,
        placeholder: t.muted_foreground,
    };
    if !disabled {
        return c;
    }
    // A framed field greys out to the muted fill with a fainter border; its text keeps 3:1 on that fill.
    let bg = if framed { t.muted } else { clear };
    let ink = faintest_readable_ink(t, bg);
    FieldColors {
        bg,
        border: if framed { t.input.opacity(0.5) } else { clear },
        text: ink,
        placeholder: ink,
    }
}

/// The muted ink eased toward the background as far as it stays at 3:1 on `fill` over every surface (background,
/// popover, sidebar): the text of a disabled control, dim but readable.
pub(crate) fn faintest_readable_ink(theme: &Theme, fill: Hsla) -> Hsla {
    const READABLE: f32 = 3.01;
    let under =
        [theme.background, theme.popover, theme.sidebar].map(|s| crate::color::over(fill, s));
    let mut ink = theme.muted_foreground;
    for step in 1..=40 {
        let next = crate::color::mix_oklab(
            theme.muted_foreground,
            theme.background,
            1. - step as f32 * 0.0125,
        );
        if under
            .iter()
            .any(|&b| crate::themes::ratio(crate::color::over(next, b), b) < READABLE)
        {
            break;
        }
        ink = next;
    }
    ink
}
