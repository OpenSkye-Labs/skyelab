//! Own UI kit, stage 6d-1, criterion 10 (the 6c-2 report): a combining accent typed right at a chip's end. Unicode
//! joins the accent to the chip's last letter, so the chip's range would end inside that cluster: the caret could not
//! stand after the chip, and Backspace or Left from the end took the chip with the accent. A chip's edges are caret
//! stops of their own: the accent stays a separate step after the chip, and the chip stays whole.

use super::text_edit::{Buffer, Intent};
use super::text_tokens::{TextContent, Token};

fn chip_then(typed: &str) -> Buffer {
    let (_, spans) = TextContent::new("@chip")
        .with_token(0..5, Token::new("@chip"))
        .expect("the token covers its text")
        .into_parts();
    let mut b = Buffer::default();
    b.set_text("@chip");
    b.set_spans(spans);
    assert!(b.replace(5..5, typed, Intent::Typing));
    b
}

#[test]
fn an_accent_at_a_chip_s_end_is_its_own_caret_step() {
    let b = chip_then("\u{301}");
    assert_eq!(b.text(), "@chip\u{301}");
    let ranges: Vec<_> = b.spans().iter().map(|s| (s.range().start, s.range().end)).collect();
    assert_eq!(ranges, [(0, 5)], "the chip stays whole");
    assert_eq!(b.prev_grapheme(7), 5, "Backspace and Left from the end stop at the chip's end");
    assert_eq!(b.snap(5), 5, "the caret can stand after the chip");
    assert_eq!(b.next_grapheme(5), 7);
    assert_eq!(b.next_grapheme(0), 5, "the chip is still one step");
}

#[test]
fn an_accent_after_plain_text_still_joins_its_letter() {
    let mut b = Buffer::default();
    b.set_text("chip");
    assert!(b.replace(4..4, "\u{301}", Intent::Typing));
    assert_eq!(b.prev_grapheme(6), 3, "p and its accent are one step");
}
