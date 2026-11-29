//! Own UI kit, stage 7b (.agent/plans/2026-11-29-own-ui-kit-markdown-skin.md), criteria 3 and 4: code blocks get
//! gpui-component's colors, color for color, from our highlighter and our highlight theme.
//!
//! `tests/fixtures/code-names.json` holds, for each fenced block, the highlight names gpui-component 0.11.0's syntect
//! backend gives each byte range. It was written by running that backend's own code over the blocks (the plan's
//! reference spike), because its highlighter is private to it.

use crate::HighlightTheme;
use crate::highlight_theme::NAMES;
use gpui::HighlightStyle;
use gpui_component::highlighter::HighlightTheme as TheirTheme;
use std::ops::Range;

/// Stage 8j-1: the running test's frozen record of what gpui-component produced (`crate::test_support::frozen`).
fn record() -> crate::test_support::frozen::Record {
    crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn our_default_code_colors_are_gpui_components() {
    let mut record = record();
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
            record.check(
                format!("{name}, dark {dark}"),
                format!("{:?}", theirs.style(name)),
            );
            assert_eq!(ours.style(name), theirs.style(name), "{name}, dark {dark}");
        }
    }
    record.finish();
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
    // gpui-component pads to the block's end for a language it knows, and every fixture language is one.
    if at < case.code.len() {
        out.push((at..case.code.len(), HighlightStyle::default()));
    }
    out
}

#[test]
fn code_blocks_get_gpui_components_colors_in_every_language() {
    let cases = cases();
    assert!(cases.len() >= 20, "the fixture covers the common languages");
    let mut record = record();
    for dark in [false, true] {
        let ours = HighlightTheme::default(dark);
        let their = if dark {
            TheirTheme::default_dark()
        } else {
            TheirTheme::default_light()
        };
        for case in &cases {
            let want = theirs(case, &their);
            record.check(format!("{} (dark {dark})", case.lang), format!("{want:?}"));
            assert_eq!(
                crate::syntax::highlight_code(&case.lang, &case.code, &ours),
                want,
                "{} (dark {dark})",
                case.lang
            );
        }
    }
    record.finish();
}

#[test]
fn unknown_and_plain_languages_stay_uncolored() {
    let theme = HighlightTheme::default(false);
    // `shell` too: gpui-component's syntect lookup doesn't know it (the reference spike).
    for lang in ["", "text", "plain", "shell", "no-such-language"] {
        assert!(
            crate::syntax::highlight_code(lang, "let x = 1;", &theme).is_empty(),
            "{lang:?}"
        );
    }
}

/// A theme file's `highlight` loads, or is refused, as gpui-component's own reading of it does.
#[test]
fn highlight_objects_load_where_gpui_component_s_do() {
    use gpui_component::highlighter::HighlightThemeStyle;
    use serde_json::json;
    let cases = [
        json!({"syntax": {"comment": {"color": "#ff0000"}, "comment.doc": null}}),
        json!({"syntax": {"keyword": {"font_weight": 700, "font_style": "italic"}}}),
        json!({"syntax": {"keyword": {"font_weight": 650}}}),
        json!({"syntax": {"keyword": {"font_style": "oblique"}}}),
        json!({"syntax": {"keyword": {"color": "not a color"}}}),
        json!({"editor.background": "#ffffff"}),
    ];
    let mut record = record();
    for case in &cases {
        let theirs = serde_json::from_value::<HighlightThemeStyle>(case.clone());
        record.check(format!("{case}: loads"), theirs.is_ok().to_string());
        let ours = HighlightTheme::from_json("t", false, case);
        assert_eq!(
            ours.is_ok(),
            theirs.is_ok(),
            "{case}: ours {:?}",
            ours.err()
        );
        if let (Ok(ours), Ok(theirs)) = (ours, theirs) {
            let theirs = theirs.syntax;
            for name in NAMES {
                record.check(
                    format!("{case}: {name}"),
                    format!("{:?}", theirs.style(name)),
                );
                assert_eq!(ours.style(name), theirs.style(name), "{case}: {name}");
            }
        }
    }
    record.finish();
}
