//! #330: what each Markdown construct in the composer's prompt draws as, and its markers' reveal.

use super::md_live::{Style, Tone, styles};
use std::ops::Range;

/// The style of the byte at `at`, plain when no run covers it.
fn at(text: &str, caret: usize, tokens: &[Range<usize>], at: usize) -> Style {
    styles(text, caret, tokens)
        .into_iter()
        .find(|(r, _)| r.contains(&at))
        .map_or(Style::default(), |(_, s)| s)
}

/// The style at the first byte of `needle` in `text`, with the caret at the text's end.
fn of(text: &str, needle: &str) -> Style {
    let i = text.find(needle).expect("needle in text");
    at(text, text.len(), &[], i)
}

#[test]
fn block_constructs() {
    let heading = of("## Plan", "Plan");
    assert!(heading.bold);
    assert_eq!(of("## Plan", "##").tone, Tone::Muted, "caret on the line");
    assert_eq!(of("> said", "said").tone, Tone::Muted);
    assert_eq!(of("- milk", "-").tone, Tone::Muted);
    assert_eq!(of("- milk", "milk"), Style::default());
    assert_eq!(of("12. twelve", "12.").tone, Tone::Muted);
    assert_eq!(of("- [ ] todo", "[ ]").tone, Tone::Muted);
    assert!(!of("- [ ] todo", "todo").strike);
    let done = of("- [x] done", "done");
    assert!(done.strike && done.tone == Tone::Muted);
    assert_eq!(of("a\n---\nb", "---").tone, Tone::Muted);
    assert_eq!(of("a\n---\nb", "b"), Style::default());
}

#[test]
fn a_code_block_is_mono_to_its_closing_fence_and_its_inside_is_not_parsed() {
    let text = "```rust\nlet **x** = 1;\n```\nafter **b**";
    assert!(of(text, "let").mono);
    assert!(!of(text, "x").bold, "no inline Markdown in a code block");
    assert!(of(text, "```rust").mono);
    assert!(!of(text, "after").mono);
    assert!(of(text, "b").bold);
    assert!(of("```\nopen to the end", "open").mono, "unclosed runs to the end");
}

#[test]
fn inline_constructs() {
    let t = "a **bold** *it* _em_ `code` ~~gone~~ [site](https://x.dev)";
    assert!(of(t, "bold").bold);
    assert!(of(t, "it").italic);
    assert!(of(t, "em").italic);
    let code = of(t, "code");
    assert!(code.mono && code.fill);
    assert!(of(t, "gone").strike);
    assert_eq!(of(t, "site").tone, Tone::Link);
    assert_eq!(of(t, "a "), Style::default());
    assert!(of("**bold _both_**", "both").bold && of("**bold _both_**", "both").italic);
    assert!(!of("snake_case_name", "case").italic, "snake_case is not emphasis");
    assert!(!of("2 * 3 * 4", "3").italic, "spaced stars are not emphasis");
    assert!(!of("**", "*").bold);
}

#[test]
fn markers_are_faint_until_the_caret_enters_their_span() {
    let t = "x **bold** y";
    let star = t.find("**").expect("marker");
    assert_eq!(at(t, 0, &[], star).tone, Tone::Faint, "caret before the span");
    assert_eq!(at(t, t.len(), &[], star).tone, Tone::Faint, "caret after it");
    for caret in [2, 5, 10] {
        assert_eq!(at(t, caret, &[], star).tone, Tone::Muted, "caret at {caret}");
    }
    let fence = "```\ncode\n```";
    assert_eq!(at(fence, 5, &[], 0).tone, Tone::Faint);
    assert_eq!(at(fence, 1, &[], 0).tone, Tone::Muted);
}

#[test]
fn a_token_is_never_styled_as_a_link() {
    let t = "see [notes.md](skyelab-context:1) and **this**";
    let chip = t.find('[').expect("chip")..t.find(')').expect("chip end") + 1;
    for i in chip.clone() {
        assert_eq!(at(t, 0, std::slice::from_ref(&chip), i), Style::default(), "byte {i}");
    }
    assert_eq!(at(t, 0, &[], chip.start + 1).tone, Tone::Link, "the same text untokened is a link");
    assert!(at(t, 0, &[chip], t.find("this").expect("this")).bold);
}

#[test]
fn runs_are_sorted_apart_and_inside_the_text() {
    let t = "# **h** `c` [l](u)\n- [x] ~~s~~\n```\nz\n```\n\u{4f60}\u{597d} *\u{4f60}*";
    let runs = styles(t, 3, &[]);
    for w in runs.windows(2) {
        assert!(w[0].0.end <= w[1].0.start, "{runs:?}");
    }
    for (r, _) in &runs {
        assert!(r.end <= t.len() && t.is_char_boundary(r.start) && t.is_char_boundary(r.end));
    }
}

#[test]
fn a_closing_underscore_inside_a_word_closes_nothing() {
    assert!(!of("see _private_field here", "private").italic);
    assert!(of("an _em_ word", "em").italic);
}

#[test]
fn inline_triple_backticks_open_no_block() {
    let t = "```ls``` fails\nnext";
    assert!(!of(t, "next").mono);
}

#[test]
fn a_full_paste_of_dense_markdown_styles_every_construct() {
    // The sweep is one pass: 6,000 lines of nested spans (a quadratic one took seconds here).
    let text = "**a _b_** `c` [d](e)\n".repeat(6000);
    let runs = styles(&text, 0, &[]);
    assert!(runs.len() > 6000 * 4, "{}", runs.len());
    let long = "[".repeat(60_000);
    assert!(styles(&long, 0, &[]).is_empty(), "a line of brackets links nothing");
}
