//! #129: the one helper that turns hidden bidi and zero-width characters into visible tokens before text is drawn.

use skyelab_core::hidden_text::{has_hidden, invisible, reveal, reveal_markdown};
use std::borrow::Cow;

#[test]
fn bidi_controls_become_named_tokens() {
    let cases = [
        ('\u{202A}', "⟪LRE⟫"),
        ('\u{202B}', "⟪RLE⟫"),
        ('\u{202C}', "⟪PDF⟫"),
        ('\u{202D}', "⟪LRO⟫"),
        ('\u{202E}', "⟪RLO⟫"),
        ('\u{2066}', "⟪LRI⟫"),
        ('\u{2067}', "⟪RLI⟫"),
        ('\u{2068}', "⟪FSI⟫"),
        ('\u{2069}', "⟪PDI⟫"),
        ('\u{200E}', "⟪LRM⟫"),
        ('\u{200F}', "⟪RLM⟫"),
        ('\u{061C}', "⟪ALM⟫"),
        ('\u{200B}', "⟪ZWSP⟫"),
    ];
    for (c, token) in cases {
        assert_eq!(reveal(&format!("a{c}b")), format!("a{token}b"), "{c:?}");
        assert!(has_hidden(&format!("a{c}b")), "{c:?}");
    }
    assert_eq!(
        reveal("echo \"abc\u{202E}def-gnp.exe\""),
        "echo \"abc⟪RLO⟫def-gnp.exe\""
    );
}

#[test]
fn other_invisible_format_characters_show_their_code_point() {
    for (c, token) in [
        ('\u{FEFF}', "⟪U+FEFF⟫"),
        ('\u{2060}', "⟪U+2060⟫"),
        ('\u{00AD}', "⟪U+00AD⟫"),
        ('\u{2028}', "⟪U+2028⟫"),
        ('\u{E0041}', "⟪U+E0041⟫"),
    ] {
        assert_eq!(reveal(&format!("a{c}b")), format!("a{token}b"), "{c:?}");
    }
}

#[test]
fn natural_text_and_emoji_stay_as_they_are() {
    for s in [
        "مرحبا بالعالم",
        "שלום עולם",
        "mixed English and العربية",
        "👨\u{200D}👩\u{200D}👧 family",
        "می\u{200C}خواهم",
        "❤\u{FE0F}",
        "plain ascii",
    ] {
        assert!(
            matches!(reveal(s), Cow::Borrowed(_)),
            "{s:?} unchanged and borrowed"
        );
        assert!(!has_hidden(s), "{s:?}");
    }
}

#[test]
fn reveal_works_char_by_char_so_streaming_appends_stay_prefixes() {
    let (a, b) = ("abc\u{202E}d", "\u{2066}ef");
    assert_eq!(
        reveal(&format!("{a}{b}")),
        format!("{}{}", reveal(a), reveal(b))
    );
}

#[test]
fn invisible_is_the_wider_set_auto_allow_refuses() {
    for c in [
        '\u{202E}',
        '\u{200D}',
        '\u{200C}',
        '\u{FE0F}',
        '\u{E0041}',
        '\u{2069}',
    ] {
        assert!(invisible(c), "{c:?}");
    }
    for c in ['a', 'م', 'ש', ' ', '\n'] {
        assert!(!invisible(c), "{c:?}");
    }
}

#[test]
fn markdown_character_references_to_hidden_characters_become_tokens() {
    assert_eq!(
        reveal_markdown("a&#x202E;b &#8238;c &rlm;d"),
        "a⟪RLO⟫b ⟪RLO⟫c ⟪RLM⟫d"
    );
    assert_eq!(reveal_markdown("x\u{2066}y"), "x⟪LRI⟫y");
    for plain in [
        "AT&T &amp; &#169; &lt;b&gt;",
        "&#x200D; joins",
        "a & b",
        "&#xZZ;",
        "&",
    ] {
        assert_eq!(reveal_markdown(plain), plain, "{plain}");
    }
}
