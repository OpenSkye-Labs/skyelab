//! Own UI kit, stage 7b (.agent/plans/2026-11-29-own-ui-kit-markdown-skin.md), criteria 3 and 4: code blocks get
//! gpui-component's colors, color for color, from our highlighter and our highlight theme.
//!
//! `tests/fixtures/code-names.json` holds, for each fenced block, the highlight names gpui-component 0.11.0's syntect
//! backend gives each byte range. It was written by running that backend's own code over the blocks (the plan's
//! reference spike), because its highlighter is private to it.

use crate::ui::HighlightTheme;
use crate::ui::markdown;
use gpui::HighlightStyle;
use gpui_component::highlighter::HighlightTheme as TheirTheme;
use std::ops::Range;

/// Every highlight name gpui-component's themes define.
const NAMES: [&str; 41] = [
    "attribute",
    "boolean",
    "comment",
    "comment.doc",
    "constant",
    "constructor",
    "embedded",
    "emphasis",
    "emphasis.strong",
    "enum",
    "function",
    "hint",
    "keyword",
    "label",
    "link_text",
    "link_uri",
    "number",
    "operator",
    "predictive",
    "preproc",
    "primary",
    "property",
    "punctuation",
    "punctuation.bracket",
    "punctuation.delimiter",
    "punctuation.list_marker",
    "punctuation.special",
    "string",
    "string.escape",
    "string.regex",
    "string.special",
    "string.special.symbol",
    "tag",
    "tag.doctype",
    "text.code.span",
    "text.literal",
    "title",
    "type",
    "variable",
    "variable.special",
    "variant",
];

#[test]
fn our_default_code_colors_are_gpui_components() {
    for dark in [false, true] {
        let ours = HighlightTheme::default(dark);
        let theirs = if dark {
            TheirTheme::default_dark()
        } else {
            TheirTheme::default_light()
        };
        assert_eq!(ours.dark, dark);
        for name in NAMES
            .iter()
            .chain(&["keyword.control", "string.quoted.double", "nothing"])
        {
            assert_eq!(ours.style(name), theirs.style(name), "{name}, dark {dark}");
        }
    }
}

#[derive(serde::Deserialize)]
struct Case {
    lang: String,
    code: String,
    /// `[start, end, name]`, in order.
    names: Vec<(usize, usize, String)>,
}

fn cases() -> Vec<Case> {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/code-names.json");
    let text = std::fs::read_to_string(&path).expect("the reference fixture");
    serde_json::from_str(&text).expect("the fixture parses")
}

/// What gpui-component paints for `case`: its names resolved by its theme, gaps in the default style.
fn theirs(case: &Case, theme: &TheirTheme) -> Vec<(Range<usize>, HighlightStyle)> {
    let mut out = Vec::new();
    let mut at = 0;
    for (start, end, name) in &case.names {
        if at < *start {
            out.push((at..*start, HighlightStyle::default()));
        }
        out.push((*start..*end, theme.style(name).unwrap_or_default()));
        at = *end;
    }
    // Every fixture language is one syntect knows, so the whole block is covered.
    if at < case.code.len() {
        out.push((at..case.code.len(), HighlightStyle::default()));
    }
    out
}

#[test]
fn code_blocks_get_gpui_components_colors_in_every_language() {
    let cases = cases();
    assert!(cases.len() >= 20, "the fixture covers the common languages");
    for dark in [false, true] {
        let ours = HighlightTheme::default(dark);
        let their = if dark {
            TheirTheme::default_dark()
        } else {
            TheirTheme::default_light()
        };
        for case in &cases {
            assert_eq!(
                markdown::highlight_code(&case.lang, &case.code, &ours),
                theirs(case, &their),
                "{} (dark {dark})",
                case.lang
            );
        }
    }
}

#[test]
fn unknown_and_plain_languages_stay_uncolored() {
    let theme = HighlightTheme::default(false);
    // `shell` too: gpui-component's syntect lookup doesn't know it (the reference spike).
    for lang in ["", "text", "plain", "shell", "no-such-language"] {
        assert!(
            markdown::highlight_code(lang, "let x = 1;", &theme).is_empty(),
            "{lang:?}"
        );
    }
}
