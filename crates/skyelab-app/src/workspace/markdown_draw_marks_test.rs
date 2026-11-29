//! What a reply holds before its first draw survives that draw handing the view its block parser: find marks set
//! while find is open, and a long text parsed (without the parser) before it.

use super::markdown_draw_test::{St, frame, window};
use crate::ui::markdown::own;
use gpui::{AppContext as _, TestAppContext};

#[gpui::test]
fn marks_set_before_the_first_draw_stay(cx: &mut TestAppContext) {
    let (view, cx) = window(cx, "", false, 640.);
    let state = cx.new(|cx| own::TextViewState::markdown("hello world\n", cx));
    state.update(cx, |s, cx| {
        s.set_range_highlights([own::RangeHighlight::new(0..5, gpui::red())], cx)
            .expect("in the text")
    });
    view.update(cx, |v, cx| {
        v.st = St::Ours(state.clone());
        cx.notify();
    });
    let _ = frame(cx);
    let painted = frame(cx).0.iter().any(|q| q.contains("h: 0.0, s: 1.0, l: 0.5"));
    assert!(painted, "the mark is still painted after the first draw");
}

/// A long reply parsed in the background before the view first draws is parsed again with the parser that draw
/// brings, so its mermaid fence draws as the card, not as a code block with a copy button.
#[gpui::test]
fn a_long_text_parsed_before_the_first_draw_gets_the_parser(cx: &mut TestAppContext) {
    let src = format!("```mermaid\ngraph TD\n  A-->B\n```\n\n{}", "Plain words here.\n\n".repeat(300));
    assert!(src.len() > 4096, "past the size parsed at once");
    let (view, cx) = window(cx, "", false, 640.);
    let state = cx.new(|cx| own::TextViewState::markdown(&src, cx));
    cx.run_until_parked();
    view.update(cx, |v, cx| {
        v.st = St::Ours(state.clone());
        cx.notify();
    });
    let _ = frame(cx);
    assert!(frame(cx).2.is_empty(), "no code block copy button: the fence is the card");
}
