//! The bounds on HTML that reaches html5ever's tree builder, and what HTML past them shows instead, both from one
//! linear pass of its tokenizer.

use html5ever::tendril::StrTendril;
use html5ever::tokenizer::{
    BufferQueue, TagKind, Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerOpts,
    states::RawKind,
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

/// One pass of html5ever's tokenizer (linear, no tree) over `html`, for the bounds and the plain-text fallback.
#[derive(Default)]
struct Scan {
    start_tags: Cell<usize>,
    open: Cell<[usize; FORMATTING.len()]>,
    most_open: Cell<usize>,
    /// Inside `<script>` or `<style>`: their text is dropped.
    skipping: RefCell<Option<String>>,
    text: RefCell<String>,
}

impl TokenSink for Scan {
    type Handle = ();

    fn process_token(&self, token: Token, _line: u64) -> TokenSinkResult<()> {
        match token {
            Token::TagToken(tag) => {
                let name = &*tag.name;
                let mut open = self.open.get();
                let formatting = FORMATTING.iter().position(|f| *f == name);
                if tag.kind == TagKind::EndTag {
                    if let Some(i) = formatting {
                        open[i] = open[i].saturating_sub(1);
                        self.open.set(open);
                    }
                    if self.skipping.borrow().as_deref() == Some(name) {
                        *self.skipping.borrow_mut() = None;
                    }
                    return TokenSinkResult::Continue;
                }
                self.start_tags.set(self.start_tags.get() + 1);
                if let Some(i) = formatting {
                    open[i] += 1;
                    self.open.set(open);
                    self.most_open
                        .set(self.most_open.get().max(open.iter().sum()));
                }
                if tag.self_closing {
                    return TokenSinkResult::Continue;
                }
                let raw = match name {
                    "script" => Some(RawKind::ScriptData),
                    "style" | "xmp" | "iframe" | "noembed" | "noframes" | "noscript" => {
                        Some(RawKind::Rawtext)
                    }
                    "title" | "textarea" => Some(RawKind::Rcdata),
                    "plaintext" => return TokenSinkResult::Plaintext,
                    _ => None,
                };
                if matches!(name, "script" | "style") {
                    *self.skipping.borrow_mut() = Some(name.to_owned());
                }
                raw.map_or(TokenSinkResult::Continue, TokenSinkResult::RawData)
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

/// Whether `html` is small enough for the tree builder: few enough start tags and open formatting elements. The
/// open count only over-estimates what html5ever keeps open (it also closes them at table cells and markers).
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
        assert!(
            !within_bounds(&"<i>".repeat(2_049)),
            "past the start-tag cap"
        );
        assert!(within_bounds(&"<br>".repeat(2_048)), "at the start-tag cap");
    }
}
