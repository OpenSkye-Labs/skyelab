//! A project's monogram: T3's fallback tile when a project has no favicon, two letters in the project's own color.

use super::RADIUS_SM;
use crate::{ActiveTheme as _, Theme};
use gpui::{App, FontWeight, Hsla, IntoElement, SharedString, Window, div, prelude::*, px};

/// A project's 16 px monogram tile, T3's fallback when a project has no favicon: up to two letters ([`initials`]) tinted
/// with the project's own color ([`project_color`]), the same in every session.
#[derive(IntoElement)]
pub struct Monogram {
    letters: SharedString,
    name: SharedString,
}

impl Monogram {
    pub fn new(name: &str) -> Self {
        Self {
            letters: initials(name).into(),
            name: SharedString::from(name.to_owned()),
        }
    }
}

/// A project name's two letters, as T3's monograms read: the first letters of its first two words ("dice-app": DA),
/// else a one-word name's first and last ("skyelab": SB); "·" when it has no letter or digit.
pub fn initials(name: &str) -> String {
    let words: Vec<&str> = name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let letters: Vec<char> = match words.as_slice() {
        [] => return "·".into(),
        [one] => {
            let first = one.chars().next();
            let last = one.chars().last().filter(|_| one.chars().nth(1).is_some());
            first.into_iter().chain(last).collect()
        }
        [a, b, ..] => [a, b].iter().filter_map(|w| w.chars().next()).collect(),
    };
    // An uppercase letter can be several ("ß": "SS"): keep each one's first.
    letters
        .into_iter()
        .filter_map(|c| c.to_uppercase().next())
        .collect()
}

/// The hues a project's monogram can take: the account hues and two between them. No red: a project never reads as
/// an error.
pub fn project_palette(theme: &Theme) -> [Hsla; 7] {
    use super::color::mix_oklab;
    [
        theme.blue,
        theme.magenta,
        theme.cyan,
        theme.green,
        theme.yellow,
        mix_oklab(theme.blue, theme.magenta, 0.5),
        mix_oklab(theme.green, theme.cyan, 0.5),
    ]
}

/// Project `name`'s color by hash alone (FNV-1a), the same in every session and on every OS.
pub fn project_color(theme: &Theme, name: &str) -> Hsla {
    let palette = project_palette(theme);
    // The modulo is < 7, so the cast can't truncate.
    palette[(super::fnv1a(name) % palette.len() as u64) as usize]
}

impl RenderOnce for Monogram {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let color = project_color(theme, &self.name);
        div()
            .flex_shrink_0()
            .size(px(16.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(RADIUS_SM)
            .bg(color.opacity(0.14))
            .text_color(super::ink(theme, color))
            .font_family(theme.mono_font_family.clone())
            .text_size(px(7.5))
            .font_weight(FontWeight::BOLD)
            .child(self.letters)
    }
}
