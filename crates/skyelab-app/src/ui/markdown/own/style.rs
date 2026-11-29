//! The look our markdown draws with, read from our theme: the same values `markdown::install` gives the engine.

use crate::ui::{ActiveTheme as _, HighlightTheme};
use gpui::{App, Hsla, Pixels, Rems, SharedString, rems};
use std::sync::Arc;

#[derive(Clone)]
pub(super) struct Style {
    pub muted: Hsla,
    pub link: Hsla,
    pub code_background: Hsla,
    pub inline_code_background: Hsla,
    pub border: Hsla,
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
            border: theme.border,
            paragraph_gap: rems(0.75),
            radius: theme.radius,
            mono: theme.mono_font_family.clone(),
            mono_size: theme.mono_font_size,
            dark: theme.is_dark(),
            colors: theme.highlight_theme.clone(),
        }
    }
}
