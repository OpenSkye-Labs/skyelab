//! gpui-base's markdown engine, which the app drew replies with until own UI kit 7d-2: kept for tests only, as the
//! reference our drawing (`super::own`) is compared with, until stage 8 removes gpui-base (8k deletes this module and
//! the tests' engine halves). [`install`] styles it from our theme as the app did.

use crate::ui::syntax::highlight_code;
pub use gpui_base::TextView;
pub use gpui_base::text::{
    CodeBlock, MarkdownNode, MarkdownParseContext, RangeHighlight, RenderedText, TableData,
    TextViewState,
};

use crate::ui::ActiveTheme as _;
use gpui::{App, HighlightStyle, StyleRefinement, Styled as _};
use gpui_base::text::TextViewMotion;
use gpui_base::{Easing, TextViewDefaults, TextViewStyle};
use std::sync::Arc;

/// The motion for a reply: `live` words fade in as they stream; a finished reply shows at once.
pub fn stream_fade(live: bool) -> TextViewMotion {
    if !live {
        return TextViewMotion::default();
    }
    TextViewMotion::default()
        .with_stream_fade(super::FADE)
        .with_stream_fade_stagger(super::STAGGER)
        .with_stream_fade_easing(Easing::EaseOut)
}

/// Installs the engine's defaults from our theme: every text view's style, our code block colors, and text that
/// follows its container's color. A test calls it after setting the theme, as `themes::show` did after the bridge.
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
    let colors: Arc<crate::ui::HighlightTheme> = theme.highlight_theme.clone();
    TextViewDefaults::new()
        .with_style(style)
        .with_code_block_highlighter(move |block: &CodeBlock| match block.lang() {
            Some(lang) => highlight_code(&lang, &block.code(), &colors),
            None => Vec::new(),
        })
        .with_inherit_text_color(true)
        .install(cx);
}

/// Whether the timeline draws replies with the engine: tests turn it on to compare ours with it in the app's views.
struct InTimeline(bool);

impl gpui::Global for InTimeline {}

#[cfg(unix)] // its callers, the timeline tests, run on unix only
pub fn draw_timeline(cx: &mut App, on: bool) {
    cx.set_global(InTimeline(on));
}

pub fn in_timeline(cx: &App) -> bool {
    cx.try_global::<InTimeline>().is_some_and(|g| g.0)
}
