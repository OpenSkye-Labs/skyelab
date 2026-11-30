//! What the composer asks of a text input beyond typing: inline tokens ([`super::text_tokens`]), the program's own
//! edits (they apply while read-only and are not capped like a paste), and moving to another window.

use super::TextInput;
use super::text_edit::{Intent, line_breaks};
use super::text_tokens::{TextContent, Token, TokenError, TokenSpan};
use gpui::{App, ClipboardItem, Context, Window};
use std::{ops::Range, rc::Rc};

/// Sees each paste first; `true` takes it, so nothing is inserted.
pub(super) type PasteHook = Rc<dyn Fn(&ClipboardItem, &mut Window, &mut App) -> bool>;

impl TextInput {
    pub fn tokens(&self) -> &[TokenSpan] {
        self.buffer.spans()
    }

    #[cfg(test)]
    pub fn content(&self) -> TextContent {
        TextContent::from_parts(self.value(), self.buffer.spans().to_vec())
    }

    /// [`Self::set_value`] with tokens: no `Change`, no history. A single-line input drops the tokens.
    pub fn set_content(
        &mut self,
        content: TextContent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (text, spans) = content.into_parts();
        self.set_value(&text, window, cx);
        // Line breaks the input normalized move the ranges: the tokens can't be trusted then.
        if self.is_multi_line() && self.buffer.text() == text.as_ref() {
            self.buffer.set_spans(spans);
        }
    }

    /// Replaces the tokens over the text as it is; the text, the selection and the undo history stay.
    pub fn set_tokens(
        &mut self,
        content: TextContent,
        cx: &mut Context<Self>,
    ) -> Result<(), TokenError> {
        if !self.is_multi_line() {
            return Err(TokenError::Unsupported);
        }
        let (text, spans) = content.into_parts();
        if text.as_ref() != self.buffer.text() {
            return Err(TokenError::TextMismatch);
        }
        if self.buffer.marked().is_some() {
            return Err(TokenError::CompositionActive);
        }
        let sel = self.buffer.range();
        let cuts = |at: usize| {
            spans
                .iter()
                .any(|s| s.range().start < at && at < s.range().end)
        };
        if cuts(sel.start) || cuts(sel.end) {
            return Err(TokenError::SplitsSelection);
        }
        self.buffer.set_spans(spans);
        cx.notify();
        Ok(())
    }

    /// Keeps the tokens held and adds each `found` one, except one the selection sits inside, one whose text isn't
    /// the text at its range, and one over a held or earlier one. Nothing changes during an input method's
    /// composition: the next call after it catches up.
    pub fn merge_tokens(
        &mut self,
        found: impl IntoIterator<Item = (Range<usize>, Token)>,
        cx: &mut Context<Self>,
    ) {
        let text = self.value();
        let sel = self.buffer.range();
        let inside = |r: &Range<usize>| {
            [sel.start, sel.end]
                .iter()
                .any(|&at| r.start < at && at < r.end)
        };
        let mut spans = self.buffer.spans().to_vec();
        let held = spans.len();
        for (range, token) in found.into_iter().filter(|(r, _)| !inside(r)) {
            let Ok(one) = TextContent::new(text.clone()).with_token(range, token) else {
                continue;
            };
            let Some(span) = one.into_parts().1.pop() else {
                continue;
            };
            let at = spans.partition_point(|s| s.range().end <= span.range().start);
            if spans
                .get(at)
                .is_none_or(|s| s.range().start >= span.range().end)
            {
                spans.insert(at, span);
            }
        }
        if spans.len() > held {
            match self.set_tokens(TextContent::from_parts(text, spans), cx) {
                Ok(()) | Err(TokenError::CompositionActive) => {}
                Err(e) => {
                    debug_assert!(false, "the field's own text and tokens were refused: {e:?}")
                }
            }
        }
    }

    /// Selects `range` (bytes), grown to whole tokens.
    pub fn set_selected_range(&mut self, range: Range<usize>, cx: &mut Context<Self>) {
        let len = self.buffer.text().len();
        self.buffer.select(range.start.min(len), range.end.min(len));
        self.revealed = None;
        cx.notify();
    }

    /// The program replaces the selection with `text`: one undo step and a `Change`, even while read-only.
    pub fn replace(&mut self, text: impl AsRef<str>, window: &mut Window, cx: &mut Context<Self>) {
        let range = self.buffer.range();
        self.program_edit(range, text.as_ref(), window, cx);
    }

    /// The program inserts `text` at the caret (the selection's moving end); the caret ends after it.
    pub fn insert(&mut self, text: impl AsRef<str>, window: &mut Window, cx: &mut Context<Self>) {
        let at = self.buffer.head();
        self.program_edit(at..at, text.as_ref(), window, cx);
    }

    fn program_edit(
        &mut self,
        range: Range<usize>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = if self.is_multi_line() {
            line_breaks(text)
        } else {
            super::text_edit::one_line(text)
        };
        let changed = self.buffer.replace(range, &text, Intent::Atomic);
        self.edited(changed, window, cx);
    }

    /// Moves the input to `window` (its old one may be gone): its focus events come from there now. The text,
    /// tokens, selection and undo history stay.
    pub fn rebind(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focus = self.focus.clone();
        self.focus_hooks = Self::focus_hooks(&focus, window, cx);
        (self.menu, self.blur_held, self.selecting) = (None, false, false);
        self.revealed = None;
        cx.notify();
    }

    /// The selection's boxes as the last frame filled them.
    #[cfg(test)]
    pub fn selection_boxes(&self) -> Vec<gpui::Bounds<gpui::Pixels>> {
        let lines = self.area.as_ref().and_then(|a| a.lines.as_ref());
        lines.map_or_else(Vec::new, |l| l.row_boxes(&self.buffer.range()))
    }

    /// The color a text area draws its text in, with the theme's text color.
    #[cfg(test)]
    pub fn drawn_color(&self, cx: &App) -> gpui::Hsla {
        use super::ActiveTheme as _;
        let theme = cx.theme();
        let off = super::control_colors::field_colors(self.frame.framed, true, theme);
        super::text_area_element::text_color(self, theme.foreground, theme.muted_foreground, &off)
    }
}
