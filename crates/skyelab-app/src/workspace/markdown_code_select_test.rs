//! #339: a code block with Wrap lines off scrolls sideways under the reply's selection. A selection made in it keeps
//! its characters and highlight when the block scrolls after the mouse is up, and the glyphs the block's clip hides
//! (under a quote's padding) can't be selected.

use super::markdown_select_app_test::{copied, reply, show, view};
use crate::ui;
use gpui::{Bounds, Modifiers, MouseButton, Pixels, Point, ScaledPixels, ScrollDelta, ScrollEvent, VisualTestContext, point, px};

fn line() -> String {
    format!("let value = some_really_long_identifier_{}();", "and_going".repeat(30))
}

/// Turns the block's Wrap lines off.
fn unwrap(cx: &mut VisualTestContext) {
    let toggle = cx.debug_bounds("code-wrap").expect("a wrap toggle on the block");
    cx.simulate_click(toggle.center(), Modifiers::none());
    cx.run_until_parked();
}

fn scroll_right(cx: &mut VisualTestContext, by: f32) {
    let body = body(cx);
    let at = point(reply(cx).center().x, body.center().y);
    cx.simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Pixels(point(px(-by), px(0.))),
        ..Default::default()
    });
    cx.run_until_parked();
}

fn body(cx: &mut VisualTestContext) -> Bounds<Pixels> {
    cx.debug_bounds("code-body").expect("the code body")
}

/// The selection's highlight quads (device pixels), from the code body's origin.
fn highlight(cx: &mut VisualTestContext) -> Vec<Bounds<ScaledPixels>> {
    let origin = body(cx).origin;
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, cx| {
        let color = ui::ActiveTheme::theme(cx).selection;
        let origin = origin.scale(window.scale_factor());
        window
            .painted_quads()
            .iter()
            .filter(|q| q.background == color.into())
            .map(|q| Bounds::new(q.bounds.origin - origin, q.bounds.size))
            .collect()
    })
}

fn selected(cx: &mut VisualTestContext) -> String {
    super::markdown_select_parity_test::selected_text(cx)
}

fn drag(cx: &mut VisualTestContext, from: Point<Pixels>, to: Point<Pixels>) {
    cx.simulate_mouse_move(from, None, Modifiers::none());
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::none());
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn scrolling_after_the_release_keeps_the_selected_code_and_its_highlight(cx: &mut gpui::TestAppContext) {
    let (one, cx) = view(cx);
    show(&one, cx, &[format!("Run:\n\n```rust\n{}\n```\n\nand then more words.", line())]);
    unwrap(cx);
    let (b, r) = (body(cx), reply(cx));
    let y = b.top() + px(12.);
    drag(cx, point(r.left() + px(60.), y), point(r.left() + px(160.), y));
    let text = selected(cx);
    assert!(!text.is_empty() && line().contains(text.trim_end()), "the drag selected code: {text:?}");
    let quads = highlight(cx);
    assert!(!quads.is_empty(), "the selection paints");

    scroll_right(cx, 100.);
    assert!(body(cx).left() < b.left() - px(50.), "the block scrolled: {:?} vs {b:?}", body(cx));
    assert_eq!(selected(cx), text, "SHIFTED: the selection changed when the block scrolled");
    assert_eq!(copied(cx), text.trim_end(), "SHIFTED: Cmd-C copies other code after the scroll");
    assert_eq!(highlight(cx), quads, "SHIFTED: the highlight moved off its characters");
}

#[gpui::test]
fn a_double_click_on_glyphs_the_block_hides_selects_nothing(cx: &mut gpui::TestAppContext) {
    let (one, cx) = view(cx);
    show(&one, cx, &[format!("> Run:\n>\n> ```rust\n> {}\n> ```\n", line())]);
    unwrap(cx);
    let block_left = cx.debug_bounds("code-label rust").expect("the header's label").left() - px(13.);
    scroll_right(cx, 100.);
    let b = body(cx);
    let y = b.top() + px(12.);
    // Under the quote's left padding, left of the block's clip, where the scrolled line's glyphs still sit.
    let hidden = point(block_left - px(4.), y);
    assert!(hidden.x > b.left() + px(16.) && hidden.x > reply(cx).left(), "a hidden glyph is under {hidden:?}");
    cx.simulate_event(gpui::MouseDownEvent {
        button: MouseButton::Left,
        position: hidden,
        modifiers: Modifiers::none(),
        click_count: 1,
        first_mouse: false,
    });
    cx.simulate_event(gpui::MouseUpEvent { button: MouseButton::Left, position: hidden, modifiers: Modifiers::none(), click_count: 1 });
    cx.simulate_event(gpui::MouseDownEvent {
        button: MouseButton::Left,
        position: hidden,
        modifiers: Modifiers::none(),
        click_count: 2,
        first_mouse: false,
    });
    cx.simulate_event(gpui::MouseUpEvent { button: MouseButton::Left, position: hidden, modifiers: Modifiers::none(), click_count: 2 });
    cx.run_until_parked();
    assert_eq!(selected(cx), "", "HIDDEN: a double-click outside the block's clip selected a word");
    assert!(highlight(cx).is_empty(), "HIDDEN: a selection paints");
}

#[gpui::test]
fn a_selection_started_in_the_blocks_padding_keeps_its_text_after_a_scroll(cx: &mut gpui::TestAppContext) {
    let (one, cx) = view(cx);
    show(&one, cx, &[format!("Run:\n\n```rust\n{}\n```\n\nand then more words.", line())]);
    unwrap(cx);
    let b = body(cx);
    let y = b.top() + px(12.);
    // Left of the line, in the block's padding: on no glyph.
    drag(cx, point(b.left() + px(4.), y), point(b.left() + px(160.), y));
    let text = selected(cx);
    assert!(text.starts_with("let value"), "the drag selected from the line start: {text:?}");
    scroll_right(cx, 100.);
    assert!(body(cx).left() < b.left() - px(50.), "the block scrolled");
    assert_eq!(selected(cx), text, "SHIFTED: a selection started in the padding lost its start");
}
