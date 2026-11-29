//! Own UI kit, stage 6c-1 (.agent/plans/2026-11-29-own-ui-kit-composer-6c1.md), criterion 1: the inline token
//! content API (what the composer's mention chips are made of) and the programmatic edits the composer calls. A
//! token covers text equal to its own, never overlaps another, and is refused rather than half applied.

use super::TextInputEvent::Change;
use super::text_area_tokens_harness::{Engine, Spec, chips, events, open, ours, select, value};
use super::text_tokens::TokenError;
use crate::ui::{TextContent, TextInput, Token};
use gpui::TestAppContext;

fn a_rs() -> Token {
    Token::new("@a.rs").with_label("a.rs")
}

#[test]
fn content_validates_each_token() {
    let ok = TextContent::new("see @a.rs now").with_token(4..9, a_rs());
    let ok = ok.expect("a token over its own text");
    assert_eq!(ok.text().as_ref(), "see @a.rs now");
    assert_eq!(ok.tokens().len(), 1);
    assert_eq!(ok.tokens()[0].range(), 4..9);
    assert_eq!(ok.tokens()[0].token().text().as_ref(), "@a.rs");
    assert_eq!(ok.tokens()[0].token().label().as_ref(), "a.rs");

    let err = |text: &str, range: std::ops::Range<usize>, token: Token| {
        TextContent::new(text).with_token(range, token).err()
    };
    assert_eq!(err("see @b.rs now", 4..9, a_rs()), Some(TokenError::TextMismatch));
    assert_eq!(err("see @a.rs now", 4..4, a_rs()), Some(TokenError::InvalidRange));
    assert_eq!(err("see @a.rs now", 10..20, a_rs()), Some(TokenError::InvalidRange));
    // `é` as `e` plus a combining accent: byte 2 is inside one grapheme.
    let accent = "ae\u{301}b";
    assert_eq!(
        err(accent, 0..2, Token::new("ae")),
        Some(TokenError::InvalidBoundary)
    );
    assert_eq!(err("x", 0..1, Token::new("")), Some(TokenError::InvalidToken));
    assert_eq!(
        err("x", 0..1, Token::new("x").with_label("a\u{7}b")),
        Some(TokenError::InvalidToken)
    );
    let two = TextContent::new("@ab")
        .with_token(0..3, Token::new("@ab"))
        .expect("first");
    assert_eq!(
        two.with_token(1..3, Token::new("ab")).err(),
        Some(TokenError::Overlapping)
    );
}

#[gpui::test]
fn set_content_installs_text_and_tokens_with_no_history(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, "", &[]));
    let input = ours(&view, vcx);
    let content = TextContent::new("see @a.rs now")
        .with_token(4..9, a_rs())
        .expect("valid");
    input.update_in(vcx, |i, window, cx| i.set_content(content.clone(), window, cx));
    assert_eq!(value(&view, vcx), "see @a.rs now");
    assert_eq!(chips(&view, vcx), [(4, 9)]);
    assert_eq!(input.read_with(vcx, |i, _| i.cursor()), 13);
    assert_eq!(input.read_with(vcx, |i, _| i.content()), content);
    assert!(events(&view, vcx).is_empty(), "no Change for the program's text");
    vcx.simulate_keystrokes(&super::text_area_harness::cmd("z"));
    assert_eq!(value(&view, vcx), "see @a.rs now", "nothing to undo");
}

#[gpui::test]
fn set_value_drops_the_chips(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, "see @a.rs now", &[(4, 9)]));
    let input = ours(&view, vcx);
    input.update_in(vcx, |i, window, cx| i.set_value("hi", window, cx));
    assert_eq!(value(&view, vcx), "hi");
    assert!(chips(&view, vcx).is_empty());
    input.update_in(vcx, |i, window, cx| i.set_value("see @a.rs now", window, cx));
    assert!(chips(&view, vcx).is_empty(), "no chip until set_tokens");
    assert!(events(&view, vcx).is_empty());
    vcx.simulate_keystrokes(&super::text_area_harness::cmd("z"));
    assert_eq!(value(&view, vcx), "see @a.rs now", "nothing to undo");
}

#[gpui::test]
fn set_tokens_keeps_text_and_history_and_refuses_what_does_not_fit(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, "see @a.rs now", &[]));
    vcx.simulate_keystrokes("x");
    assert_eq!(value(&view, vcx), "see @a.rs nowx");
    let input = ours(&view, vcx);
    let content = |text: &str| TextContent::new(text).with_token(4..9, a_rs()).expect("valid");

    let set = |c: TextContent, vcx: &mut gpui::VisualTestContext| {
        input.update(vcx, |i, cx| i.set_tokens(c, cx))
    };
    assert_eq!(set(content("see @a.rs now"), vcx), Err(TokenError::TextMismatch));
    assert!(chips(&view, vcx).is_empty());
    assert_eq!(set(content("see @a.rs nowx"), vcx), Ok(()));
    assert_eq!(chips(&view, vcx), [(4, 9)]);
    assert_eq!(input.read_with(vcx, |i, _| i.cursor()), 14, "the caret stays");

    // A selection from 6 to the end: a token on 4..9 would cut through it.
    select(&view, vcx, 10..14);
    input.update(vcx, |i, cx| i.set_tokens(TextContent::new("see @a.rs nowx"), cx))
        .expect("no tokens always fits");
    vcx.simulate_keystrokes("shift-left shift-left shift-left shift-left shift-left shift-left");
    assert_eq!(set(content("see @a.rs nowx"), vcx), Err(TokenError::SplitsSelection));
    assert!(chips(&view, vcx).is_empty());

    vcx.simulate_keystrokes(super::text_area_harness::to_end());
    input.update_in(vcx, |i, window, cx| {
        gpui::EntityInputHandler::replace_and_mark_text_in_range(i, None, "か", None, window, cx)
    });
    assert_eq!(
        set(
            TextContent::new("see @a.rs nowxか")
                .with_token(4..9, a_rs())
                .expect("valid"),
            vcx
        ),
        Err(TokenError::CompositionActive)
    );
    assert!(chips(&view, vcx).is_empty());

    vcx.simulate_keystrokes(&super::text_area_harness::cmd("z"));
    assert_ne!(value(&view, vcx), "see @a.rs nowxか", "undo still works");
}

#[gpui::test]
fn a_single_line_input_takes_no_tokens(cx: &mut TestAppContext) {
    super::button_test::setup(cx);
    let (input, vcx) = cx.add_window_view(|window, cx| {
        let mut i = TextInput::new(window, cx);
        i.set_value("@a", window, cx);
        i
    });
    let c = TextContent::new("@a").with_token(0..2, Token::new("@a")).expect("valid");
    assert_eq!(input.update(vcx, |i, cx| i.set_tokens(c, cx)), Err(TokenError::Unsupported));
    assert!(input.read_with(vcx, |i, _| i.tokens().is_empty()));
}

#[gpui::test]
fn programmatic_edits_snap_out_of_chips_and_undo(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, "see @a.rs now", &[(4, 9)]));
    let input = ours(&view, vcx);
    select(&view, vcx, 5..7);
    assert_eq!(input.read_with(vcx, |i, _| i.selected_range()), 4..9);
    input.update_in(vcx, |i, window, cx| i.replace("x", window, cx));
    assert_eq!(value(&view, vcx), "see x now");
    assert_eq!(input.read_with(vcx, |i, _| i.cursor()), 5);
    assert!(chips(&view, vcx).is_empty());
    assert_eq!(events(&view, vcx), [Change]);

    vcx.simulate_keystrokes(&super::text_area_harness::cmd("z"));
    assert_eq!(value(&view, vcx), "see @a.rs now");
    assert_eq!(chips(&view, vcx), [(4, 9)], "undo brings the chip back");

    // An insert with the caret inside a chip goes after it.
    vcx.simulate_keystrokes(super::text_area_harness::to_end());
    input.update_in(vcx, |i, window, cx| {
        i.set_selected_range(6..6, cx);
        i.insert("@", window, cx);
    });
    assert_eq!(value(&view, vcx), "see @a.rs@ now");
    assert_eq!(chips(&view, vcx), [(4, 9)]);
    input.update_in(vcx, |i, window, cx| {
        i.set_selected_range(9..10, cx);
        i.replace("", window, cx);
    });

    // The program's own text is not cut at the 64 KiB a paste is.
    let big = "y".repeat(100 * 1024);
    input.update_in(vcx, |i, window, cx| {
        i.set_selected_range(0..0, cx);
        i.insert(&big, window, cx);
    });
    assert_eq!(value(&view, vcx).len(), big.len() + "see @a.rs now".len());
    assert_eq!(chips(&view, vcx), [(big.len() + 4, big.len() + 9)], "insert shifts the chip");
    input.update_in(vcx, |i, window, cx| {
        i.set_selected_range(0..big.len(), cx);
        i.replace(big.clone() + "z", window, cx);
    });
    assert!(value(&view, vcx).starts_with(&(big.clone() + "z")));
}
