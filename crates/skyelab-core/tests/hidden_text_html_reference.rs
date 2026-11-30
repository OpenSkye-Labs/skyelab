//! A reply's character references never reach the screen as raw hidden characters, in any form the parsers accept:
//! HTML's references without a semicolon and the full HTML5 named list.

use skyelab_core::hidden_text::{has_hidden, reveal_markdown};
use skyelab_core::markdown::Document;

fn drawn(reply: &str) -> String {
    let shown = reveal_markdown(reply);
    Document::parse(&shown, None).rendered().as_str().to_owned()
}

#[test]
fn an_html_reference_without_a_semicolon_is_not_drawn_raw() {
    for reply in ["<p>abc&#8238gnp.exe</p>\n", "<p>abc&#x202Egnp.exe</p>\n"] {
        let out = drawn(reply);
        assert!(
            !out.contains('\u{202E}'),
            "RAW_RLO_FROM_HTML_REFERENCE: {out:?}"
        );
    }
}

#[test]
fn an_html5_named_reference_to_a_hidden_character_is_not_drawn_raw() {
    for reply in [
        "a&NegativeThinSpace;b\n",
        "a&NegativeVeryThinSpace;b\n",
        "a&it;b\n",
        "a&ic;b\n",
        "a&af;b\n",
    ] {
        let out = drawn(reply);
        assert!(
            !has_hidden(&out),
            "RAW_ZWSP_FROM_NAMED_REFERENCE: {reply:?} -> {out:?}"
        );
    }
}
