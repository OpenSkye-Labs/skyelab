//! A thread row's preview line: the last reply, or while searching the matched line with the typed words marked.

use super::*;

/// A preview's text and the byte ranges of the typed words in it.
pub(in crate::workspace) type Preview = (SharedString, Vec<std::ops::Range<usize>>);

/// `text` muted in two lines at most, `words` (byte ranges) in the foreground's semibold, as T3's search excerpt.
pub(in crate::workspace) fn preview(
    text: SharedString,
    words: Vec<std::ops::Range<usize>>,
    muted: gpui::Hsla,
    theme: &crate::ui::Theme,
) -> gpui::Stateful<gpui::Div> {
    let strong = gpui::HighlightStyle {
        color: Some(theme.foreground),
        font_weight: Some(gpui::FontWeight::SEMIBOLD),
        ..Default::default()
    };
    div()
        .id("preview")
        .text_size(ui::META)
        .line_height(gpui::px(16.))
        .text_color(muted)
        .line_clamp(2)
        .text_ellipsis()
        .child(gpui::StyledText::new(text).with_highlights(words.into_iter().map(|r| (r, strong))))
}
