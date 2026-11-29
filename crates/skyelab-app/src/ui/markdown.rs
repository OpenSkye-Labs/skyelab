//! SkyeLab's markdown skin: the one place that names gpui-base's markdown engine. The app imports the engine's names
//! from here (so a later stage swaps the engine behind them), [`install`] styles every text view from our theme and
//! colors code blocks with our highlighter, and [`stream_fade`] is how a streamed reply fades in.

pub use crate::ui::syntax::highlight_code;
pub use gpui_base::TextView;
pub use gpui_base::text::{
    CodeBlock, MarkdownNode, MarkdownParseContext, RangeHighlight, RenderedText, TableData,
    TextViewState,
};

use super::ActiveTheme as _;
use gpui::{App, HighlightStyle, StyleRefinement, Styled as _};
use gpui_base::text::TextViewMotion;
use gpui_base::{Easing, TextViewDefaults, TextViewStyle};
use std::sync::Arc;
use std::time::Duration;

pub mod own;

#[cfg(test)]
mod markdown_code_test;
#[cfg(test)]
mod markdown_install_test;
#[cfg(test)]
mod markdown_parity_test;
#[cfg(test)]
mod own_fade_test;
#[cfg(test)]
mod own_mark_test;

/// How long a streamed word takes to reach full color, and how much later each next word of a chunk starts: a chunk
/// lights up as one gesture, while the fade outlasts the pause between chunks.
const FADE: Duration = Duration::from_millis(280);
const STAGGER: Duration = Duration::from_millis(10);

/// The motion for a reply: `live` words fade in as they stream; a finished reply shows at once.
pub fn stream_fade(live: bool) -> TextViewMotion {
    if !live {
        return TextViewMotion::default();
    }
    TextViewMotion::default()
        .with_stream_fade(FADE)
        .with_stream_fade_stagger(STAGGER)
        .with_stream_fade_easing(Easing::EaseOut)
}

/// Installs the markdown defaults from our theme: every text view's style, our code block colors, and text that
/// follows its container's color. Runs after each theme change, after gpui-component's bridge (which installs its
/// own).
pub fn install(cx: &mut App) {
    let theme = cx.theme();
    let r = Some(theme.radius.into());
    let rounded = || StyleRefinement {
        corner_radii: gpui::CornersRefinement {
            top_left: r,
            top_right: r,
            bottom_right: r,
            bottom_left: r,
        },
        ..Default::default()
    };
    let (table, code_block) = (rounded(), rounded());
    let style = TextViewStyle::default()
        .with_foreground(theme.foreground)
        .with_muted_foreground(theme.muted_foreground)
        .with_link(theme.link)
        .with_selection(theme.selection)
        .with_code_background(theme.muted)
        .with_border(theme.border)
        .with_code_block(code_block)
        .with_table(table)
        .with_table_head(
            StyleRefinement::default()
                .bg(theme.table_head)
                .text_color(theme.table_head_foreground),
        )
        .with_table_row_hover(theme.table_hover)
        .with_inline_code(HighlightStyle {
            background_color: Some(theme.accent),
            ..Default::default()
        })
        .with_dark(theme.is_dark());
    let colors: Arc<super::HighlightTheme> = theme.highlight_theme.clone();
    TextViewDefaults::new()
        .with_style(style)
        .with_code_block_highlighter(move |block: &CodeBlock| match block.lang() {
            Some(lang) => highlight_code(&lang, &block.code(), &colors),
            None => Vec::new(),
        })
        .with_inherit_text_color(true)
        .install(cx);
    #[cfg(test)]
    cx.set_global(LastWriter::Skin);
}

/// Who last installed the markdown defaults, for `markdown_install_test`.
#[cfg(test)]
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum LastWriter {
    Bridge,
    Skin,
}

#[cfg(test)]
impl gpui::Global for LastWriter {}

/// Whether our skin installed the markdown defaults after gpui-component's bridge last did.
#[cfg(test)]
pub(crate) fn skin_installed_last(cx: &App) -> bool {
    cx.try_global::<LastWriter>() == Some(&LastWriter::Skin)
}
