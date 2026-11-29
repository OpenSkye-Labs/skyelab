//! The bounds on HTML that reaches html5ever's tree builder, and what HTML past them shows instead, both from one
//! linear pass of its tokenizer.

use html5ever::tendril::StrTendril;
use html5ever::tokenizer::{
    BufferQueue, TagKind, Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerOpts,
};
use std::cell::{Cell, RefCell};

/// html5ever's tree builder checks scopes by walking its stack of open elements, so nesting costs the square of
/// its depth (100 KB of `<div>` took 6 s in a debug build): at most this many start tags reach it.
const MAX_START_TAGS: usize = 2_048;
/// It also rebuilds every open formatting element (`<b>`, `<i>`, ...) at each new paragraph: at most this many.
const MAX_OPEN_FORMATTING: usize = 32;

const FORMATTING: [&str; 14] = [
    "a", "b", "big", "code", "em", "font", "i", "nobr", "s", "small", "strike", "strong", "tt", "u",
];

/// One pass of html5ever's tokenizer (linear, no tree) over `html`, for the bounds and the plain-text fallback. It
/// never switches to raw text, as the tree builder does for `<style>` or `<textarea>` (but not inside `<svg>`): text
/// the tree builder reads as text can only count here as more tags, never fewer.
#[derive(Default)]
struct Scan {
    start_tags: Cell<usize>,
    /// Open formatting elements by name, one set per open table cell or other marker (`td`, `th`, `caption`,
    /// `object`, ...): an end tag only closes one opened inside the same cell, and a cell's end drops its own.
    open: RefCell<Vec<[usize; FORMATTING.len()]>>,
    open_total: Cell<usize>,
    most_open: Cell<usize>,
    /// Inside `<script>` or `<style>`: their text is dropped.
    skipping: RefCell<Option<String>>,
    text: RefCell<String>,
}

const MARKERS: [&str; 7] = [
    "td", "th", "caption", "applet", "marquee", "object", "template",
];

impl TokenSink for Scan {
    type Handle = ();

    fn process_token(&self, token: Token, _line: u64) -> TokenSinkResult<()> {
        match token {
            Token::TagToken(tag) => {
                let name = &*tag.name;
                let formatting = FORMATTING.iter().position(|f| *f == name);
                let mut open = self.open.borrow_mut();
                if open.is_empty() {
                    open.push([0; FORMATTING.len()]);
                }
                if tag.kind == TagKind::EndTag {
                    if let Some(i) = formatting
                        && let Some(cell) = open.last_mut()
                        && cell[i] > 0
                    {
                        cell[i] -= 1;
                        self.open_total.set(self.open_total.get() - 1);
                    }
                    if MARKERS.contains(&name) && open.len() > 1 {
                        let cell = open.pop().unwrap_or_default();
                        self.open_total
                            .set(self.open_total.get() - cell.iter().sum::<usize>());
                    }
                    if self.skipping.borrow().as_deref() == Some(name) {
                        *self.skipping.borrow_mut() = None;
                    }
                    return TokenSinkResult::Continue;
                }
                self.start_tags.set(self.start_tags.get() + 1);
                if let Some(i) = formatting
                    && let Some(cell) = open.last_mut()
                {
                    cell[i] += 1;
                    self.open_total.set(self.open_total.get() + 1);
                    self.most_open
                        .set(self.most_open.get().max(self.open_total.get()));
                }
                // HTML ignores `/>` on these too.
                if MARKERS.contains(&name) {
                    open.push([0; FORMATTING.len()]);
                }
                // HTML ignores `/>` on a script or style: what follows is still its text.
                if matches!(name, "script" | "style") {
                    *self.skipping.borrow_mut() = Some(name.to_owned());
                }
                TokenSinkResult::Continue
            }
            Token::CharacterTokens(chars) if self.skipping.borrow().is_none() => {
                self.text.borrow_mut().push_str(&chars);
                TokenSinkResult::Continue
            }
            _ => TokenSinkResult::Continue,
        }
    }
}

fn scan(html: &str) -> Scan {
    let input = BufferQueue::default();
    input.push_back(StrTendril::from_slice(html));
    let tokenizer = Tokenizer::new(Scan::default(), TokenizerOpts::default());
    let _ = tokenizer.feed(&input);
    tokenizer.end();
    tokenizer.sink
}

/// Whether `html` is small enough for the tree builder: few enough start tags and open formatting elements.
pub(super) fn within_bounds(html: &str) -> bool {
    let s = scan(html);
    s.start_tags.get() <= MAX_START_TAGS && s.most_open.get() <= MAX_OPEN_FORMATTING
}

/// What HTML too big for the tree builder shows: its text, white space folded; no tags, scripts, styles or comments.
pub(super) fn plain_text(html: &str) -> String {
    let text = scan(html).text.into_inner();
    text.split_ascii_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::within_bounds;

    /// html5ever rebuilds every open formatting element at each new paragraph (Noah's Ark keeps three alike, so
    /// distinct ids pass): 1,000 open over 1,000 paragraphs is a million elements, which no later check can undo.
    #[test]
    fn open_formatting_elements_past_the_cap_never_reach_the_tree_builder() {
        let opens = |n: usize| {
            (0..n)
                .map(|i| format!("<b id=\"{i}\">"))
                .collect::<String>()
        };
        let reopened = |n: usize| format!("<p>{}{}", opens(n), "</p><p>x".repeat(50));
        assert!(within_bounds(&reopened(32)), "32 open is within");
        assert!(!within_bounds(&reopened(33)), "33 open is not");
        let closed = format!("<p>{}</p>", "<b>x</b>".repeat(1_000));
        assert!(within_bounds(&closed), "closed ones don't count");
        // html5ever ignores a `</b>` whose `<b>` is outside the table cell it sits in, so that `b` stays open.
        let across_cells: String = (0..33)
            .map(|i| format!("<b id=\"{i}\"><table><td></b></table>"))
            .collect();
        assert!(
            !within_bounds(&across_cells),
            "an end tag across a cell closes nothing"
        );
        let in_cells = "<table><tr><td><b>x</b></td><td><i>y</i></td></tr></table>".repeat(100);
        assert!(
            within_bounds(&in_cells),
            "marks closed in their own cells don't add up"
        );
        assert!(
            !within_bounds(&"<i>".repeat(2_049)),
            "past the start-tag cap"
        );
        assert!(within_bounds(&"<br>".repeat(2_048)), "at the start-tag cap");
    }
}
