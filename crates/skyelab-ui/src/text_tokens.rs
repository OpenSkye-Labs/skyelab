//! Inline tokens: something in a text area that edits as one unit (the composer's mention chips). A token covers a
//! byte range of the text equal to its own text, so the field's value stays plain text; the field draws the token
//! with the renderer its [`super::TextField`] was given. The rules are the old kit 0.11's inline tokens.

use gpui::{AnyElement, App, Pixels, SharedString, Window};
use std::{ops::Range, rc::Rc};
use unicode_segmentation::GraphemeCursor;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Token {
    text: SharedString,
    label: SharedString,
}

impl Token {
    /// A token over `text`, labelled with it.
    pub fn new(text: impl Into<SharedString>) -> Self {
        let text = text.into();
        Self {
            label: text.clone(),
            text,
        }
    }

    pub fn with_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    pub fn text(&self) -> &SharedString {
        &self.text
    }

    pub fn label(&self) -> &SharedString {
        &self.label
    }

    fn is_valid(&self) -> bool {
        let clean = |s: &str| {
            !s.is_empty()
                && !s
                    .chars()
                    .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
        };
        clean(&self.text) && clean(&self.label)
    }
}

/// A token and the bytes of the text it covers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenSpan {
    range: Range<usize>,
    token: Token,
}

impl TokenSpan {
    pub fn range(&self) -> Range<usize> {
        self.range.clone()
    }

    pub fn token(&self) -> &Token {
        &self.token
    }
}

/// Why a token was refused; nothing changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenError {
    InvalidRange,
    InvalidBoundary,
    InvalidToken,
    Overlapping,
    TextMismatch,
    CompositionActive,
    SplitsSelection,
    /// A single-line input takes no tokens.
    Unsupported,
}

/// Text with its tokens, each checked as it is added.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextContent {
    text: SharedString,
    tokens: Vec<TokenSpan>,
}

fn is_grapheme_boundary(text: &str, at: usize) -> bool {
    text.is_char_boundary(at)
        && GraphemeCursor::new(at, text.len(), true)
            .is_boundary(text, 0)
            .unwrap_or(false)
}

impl TextContent {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            tokens: Vec::new(),
        }
    }

    pub fn with_token(mut self, range: Range<usize>, token: Token) -> Result<Self, TokenError> {
        if !token.is_valid() {
            return Err(TokenError::InvalidToken);
        }
        if range.start >= range.end || range.end > self.text.len() {
            return Err(TokenError::InvalidRange);
        }
        if !is_grapheme_boundary(&self.text, range.start)
            || !is_grapheme_boundary(&self.text, range.end)
        {
            return Err(TokenError::InvalidBoundary);
        }
        if self.text[range.clone()] != *token.text {
            return Err(TokenError::TextMismatch);
        }
        let at = self.tokens.partition_point(|s| s.range.end <= range.start);
        if self
            .tokens
            .get(at)
            .is_some_and(|s| s.range.start < range.end)
        {
            return Err(TokenError::Overlapping);
        }
        self.tokens.insert(at, TokenSpan { range, token });
        Ok(self)
    }

    #[cfg(test)]
    pub fn text(&self) -> &SharedString {
        &self.text
    }

    #[cfg(test)]
    pub fn tokens(&self) -> &[TokenSpan] {
        &self.tokens
    }

    pub(super) fn into_parts(self) -> (SharedString, Vec<TokenSpan>) {
        (self.text, self.tokens)
    }

    pub(super) fn from_parts(text: SharedString, tokens: Vec<TokenSpan>) -> Self {
        Self { text, tokens }
    }
}

/// What the renderer is told about the token it draws.
pub struct TokenContext {
    pub(super) span: TokenSpan,
    pub(super) selected: bool,
    pub(super) line_height: Pixels,
    pub(super) available_width: Pixels,
}

impl TokenContext {
    pub fn token(&self) -> &Token {
        &self.span.token
    }

    pub fn range(&self) -> Range<usize> {
        self.span.range()
    }

    /// The selection overlaps the token.
    pub fn is_selected(&self) -> bool {
        self.selected
    }

    pub fn line_height(&self) -> Pixels {
        self.line_height
    }

    /// The row's width when the token is placed (no limit while it is first measured): it is never drawn wider.
    pub fn available_width(&self) -> Pixels {
        self.available_width
    }
}

pub(super) type TokenRenderer = Rc<dyn Fn(&TokenContext, &mut Window, &mut App) -> AnyElement>;

/// `offset` moved out of any token it is inside: to the token's start (`left`) or end.
pub(super) fn out_of(spans: &[TokenSpan], offset: usize, left: bool) -> usize {
    match spans
        .iter()
        .find(|s| s.range.start < offset && offset < s.range.end)
    {
        Some(s) if left => s.range.start,
        Some(s) => s.range.end,
        None => offset,
    }
}

/// `range` grown to whole tokens; an empty one inside a token moves to its end.
pub(super) fn grown(spans: &[TokenSpan], range: Range<usize>) -> Range<usize> {
    if range.is_empty() {
        let at = out_of(spans, range.start, false);
        return at..at;
    }
    out_of(spans, range.start, true)..out_of(spans, range.end, false)
}

/// `range` of the text is replaced by `len` bytes: the tokens it touches go and the ones after it shift. Returns the
/// ones that went whole (relative to `range.start`); one only cut (an undo replaying an edit) is simply dropped.
pub(super) fn edit(spans: &mut Vec<TokenSpan>, range: &Range<usize>, len: usize) -> Vec<TokenSpan> {
    let mut gone = Vec::new();
    spans.retain_mut(|s| {
        if s.range.end <= range.start {
            true
        } else if s.range.start >= range.end {
            s.range = s.range.start - range.len() + len..s.range.end - range.len() + len;
            true
        } else {
            if range.start <= s.range.start && s.range.end <= range.end {
                gone.push(TokenSpan {
                    range: s.range.start - range.start..s.range.end - range.start,
                    token: s.token.clone(),
                });
            }
            false
        }
    });
    gone
}

/// Puts back tokens that [`edit`] took, at `start`.
pub(super) fn restore(spans: &mut Vec<TokenSpan>, gone: &[TokenSpan], start: usize) {
    for g in gone {
        let range = start + g.range.start..start + g.range.end;
        let at = spans.partition_point(|s| s.range.end <= range.start);
        spans.insert(
            at,
            TokenSpan {
                range,
                token: g.token.clone(),
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spans(ranges: &[(usize, usize)]) -> Vec<TokenSpan> {
        ranges
            .iter()
            .map(|&(a, b)| TokenSpan {
                range: a..b,
                token: Token::new("t"),
            })
            .collect()
    }

    fn ranges(spans: &[TokenSpan]) -> Vec<(usize, usize)> {
        spans.iter().map(|s| (s.range.start, s.range.end)).collect()
    }

    #[test]
    fn offsets_and_ranges_leave_tokens_whole() {
        let s = spans(&[(4, 9)]);
        assert_eq!((out_of(&s, 6, true), out_of(&s, 6, false)), (4, 9));
        assert_eq!(
            (out_of(&s, 4, false), out_of(&s, 9, true)),
            (4, 9),
            "edges stay"
        );
        assert_eq!(grown(&s, 5..7), 4..9);
        assert_eq!(grown(&s, 2..6), 2..9);
    }

    #[test]
    fn an_edit_drops_the_tokens_it_covers_and_shifts_the_rest() {
        let mut s = spans(&[(0, 2), (4, 9), (12, 14)]);
        let gone = edit(&mut s, &(4..9), 1);
        assert_eq!(ranges(&s), [(0, 2), (8, 10)]);
        assert_eq!(ranges(&gone), [(0, 5)]);
        // Undo: the inverse edit, then the tokens it took go back.
        edit(&mut s, &(4..5), 5);
        restore(&mut s, &gone, 4);
        assert_eq!(ranges(&s), [(0, 2), (4, 9), (12, 14)]);

        let mut at_edges = spans(&[(4, 9)]);
        edit(&mut at_edges, &(4..4), 2);
        assert_eq!(
            ranges(&at_edges),
            [(6, 11)],
            "an insert at a token's start shifts it"
        );
        edit(&mut at_edges, &(11..11), 1);
        assert_eq!(ranges(&at_edges), [(6, 11)], "one at its end leaves it");
    }
}
