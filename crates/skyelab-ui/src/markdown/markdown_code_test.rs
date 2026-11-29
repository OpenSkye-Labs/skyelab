//! Own UI kit, stage 7b (.agent/plans/2026-11-29-own-ui-kit-markdown-skin.md), criteria 3 and 4: code blocks get
//! the old kit's colors, color for color, from our highlighter and our highlight theme.
//!
//! `tests/fixtures/code-names.json` holds, for each fenced block, the highlight names the old kit's (0.11.0) syntect
//! backend gave each byte range. It was written by running that backend's own code over the blocks (the plan's
//! reference spike), because its highlighter was private to it. The colors it painted with, its default themes and
//! its reading of theme files are frozen records since stage 8j-1 (`tests/frozen/<os>/`, `test_support::frozen`).

use crate::HighlightTheme;
use crate::highlight_theme::NAMES;

/// The running test's frozen record of what the old kit produced.
fn record() -> crate::test_support::frozen::Record {
    crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn our_default_code_colors_are_gpui_components() {
    let mut record = record();
    for dark in [false, true] {
        let ours = HighlightTheme::default(dark);
        assert_eq!(ours.dark, dark);
        for name in NAMES
            .iter()
            .chain(&["keyword.control", "string.quoted.double", "nothing"])
        {
            record.check(
                format!("{name}, dark {dark}"),
                format!("{:?}", ours.style(name)),
            );
        }
    }
    record.finish();
}

#[derive(serde::Deserialize)]
struct Case {
    lang: String,
    code: String,
}

fn cases() -> Vec<Case> {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/code-names.json");
    let text = std::fs::read_to_string(&path).expect("the reference fixture");
    serde_json::from_str(&text).expect("the fixture parses")
}

/// What the old kit painted for each block (its names resolved by its theme, gaps in the default style) is frozen.
#[test]
fn code_blocks_get_gpui_components_colors_in_every_language() {
    let cases = cases();
    assert!(cases.len() >= 20, "the fixture covers the common languages");
    let mut record = record();
    for dark in [false, true] {
        let ours = HighlightTheme::default(dark);
        for case in &cases {
            let painted = crate::syntax::highlight_code(&case.lang, &case.code, &ours);
            record.check(
                format!("{} (dark {dark})", case.lang),
                format!("{painted:?}"),
            );
        }
    }
    record.finish();
}

#[test]
fn unknown_and_plain_languages_stay_uncolored() {
    let theme = HighlightTheme::default(false);
    // `shell` too: the old kit's syntect lookup didn't know it (the reference spike).
    for lang in ["", "text", "plain", "shell", "no-such-language"] {
        assert!(
            crate::syntax::highlight_code(lang, "let x = 1;", &theme).is_empty(),
            "{lang:?}"
        );
    }
}

/// A theme file's `highlight` loads, or is refused, as the old kit's own reading of it did.
#[test]
fn highlight_objects_load_where_gpui_component_s_do() {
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
        let ours = HighlightTheme::from_json("t", false, case);
        record.check(format!("{case}: loads"), ours.is_ok().to_string());
        if let Ok(ours) = ours {
            for name in NAMES {
                record.check(format!("{case}: {name}"), format!("{:?}", ours.style(name)));
            }
        }
    }
    record.finish();
}
