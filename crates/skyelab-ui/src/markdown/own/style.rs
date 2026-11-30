//! The look our markdown draws with, read from our theme: the same values `markdown::engine::install` gives the
//! engine the tests compare ours with.

use crate::{ActiveTheme as _, HighlightTheme};
use gpui::{App, Hsla, Pixels, Rems, Rgba, SharedString, rems, rgb};
use skyelab_core::markdown::Highlight;
use std::sync::Arc;

#[derive(Clone)]
pub(super) struct Style {
    pub muted: Hsla,
    pub link: Hsla,
    pub code_background: Hsla,
    pub inline_code_background: Hsla,
    /// The page under the text, which a translucent `<mark>` is read over.
    pub background: Hsla,
    /// The inline code chip's corners: the engine's `radius.sm`, which the old kit's theme bridge set to half the radius.
    pub chip_radius: Pixels,
    pub border: Hsla,
    /// A table's frame (the engine's `surface` token, which the old kit's theme bridge set from `popover`).
    pub table_background: Hsla,
    pub table_head: Hsla,
    pub table_head_foreground: Hsla,
    pub table_hover: Hsla,
    pub paragraph_gap: Rems,
    pub radius: Pixels,
    pub mono: SharedString,
    pub mono_size: Pixels,
    pub dark: bool,
    pub colors: Arc<HighlightTheme>,
}

impl Style {
    pub fn new(cx: &App) -> Self {
        let theme = cx.theme();
        // shortcut: a container whose text color inverts the theme's (a filled bubble) also recolors links, code and
        // borders in the engine; no markdown sits on one today. Add it if one ever does.
        Self {
            muted: theme.muted_foreground,
            link: theme.link,
            code_background: theme.muted,
            inline_code_background: theme.accent,
            background: theme.background,
            chip_radius: theme.radius / 2.,
            border: theme.border,
            table_background: theme.popover,
            table_head: theme.table_head,
            table_head_foreground: theme.table_head_foreground,
            table_hover: theme.table_hover,
            paragraph_gap: rems(0.75),
            radius: theme.radius,
            mono: theme.mono_font_family.clone(),
            mono_size: theme.mono_font_size,
            dark: theme.is_dark(),
            colors: theme.highlight_theme.clone(),
        }
    }
}

/// A `<mark>`'s background (its `color` attribute, else its style's `background-color`, else yellow) and the text
/// color that reads on it over `page` (none for a clear mark, which keeps the text's own), as the engine reads them.
pub fn mark_colors(mark: &Highlight, page: Hsla) -> (Hsla, Option<Hsla>) {
    let style = || {
        // The last declaration wins, as in CSS.
        mark.style.as_deref()?.split(';').rev().find_map(|decl| {
            let (key, value) = decl.split_once(':')?;
            key.trim()
                .eq_ignore_ascii_case("background-color")
                .then_some(value.trim())
        })
    };
    let color = mark
        .color
        .as_deref()
        .and_then(|c| css_color(c.trim()))
        .or_else(|| style().and_then(css_color))
        .unwrap_or_else(|| rgb(0xfef08a).into());
    (color, (color.a > 0.).then(|| readable_on(color, page)))
}

/// CSS hex or the four names the engine knows.
fn css_color(value: &str) -> Option<Hsla> {
    if value.starts_with('#') {
        return Rgba::try_from(value).ok().map(Into::into);
    }
    let hex = match value.to_ascii_lowercase().as_str() {
        "black" => 0x000000,
        "white" => 0xffffff,
        "blue" => 0x3b82f6,
        "yellow" => 0xfacc15,
        _ => return None,
    };
    Some(rgb(hex).into())
}

/// Black or white, whichever contrasts more with `mark` laid over `page` (WCAG luminance).
fn readable_on(mark: Hsla, page: Hsla) -> Hsla {
    let channel = |v: f32| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let c = page.to_rgb().blend(mark.to_rgb());
    let luminance = 0.2126 * channel(c.r) + 0.7152 * channel(c.g) + 0.0722 * channel(c.b);
    // Contrast with black is (L + 0.05) / 0.05 and with white 1.05 / (L + 0.05): equal where (L + 0.05)^2 = 0.0525.
    if (luminance + 0.05) * (luminance + 0.05) > 0.0525 {
        gpui::black()
    } else {
        gpui::white()
    }
}
