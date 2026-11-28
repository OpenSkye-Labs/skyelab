//! A click right of a soft-wrapped row's text puts the caret at the end of that row, not at the next row's start.

use super::text_area_harness::{Engine, Spec, open, ours, window_point};
use gpui::{Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, TestAppContext, point, px};

#[gpui::test]
fn a_click_past_a_wrapped_row_keeps_the_caret_on_it(cx: &mut TestAppContext) {
    let text = format!("aaaa {}", "b".repeat(60));
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, &text));
    let at = window_point(&view, vcx, point(px(150.), px(5.)));
    let m = Modifiers::default();
    vcx.simulate_event(MouseDownEvent { button: MouseButton::Left, position: at, modifiers: m, click_count: 1, first_mouse: false });
    vcx.simulate_event(MouseUpEvent { button: MouseButton::Left, position: at, modifiers: m, click_count: 1 });
    vcx.run_until_parked();
    let input = ours(&view, vcx);
    let (head, caret, text_box) = input.read_with(vcx, |i, _| {
        (i.cursor(), i.caret_bounds().expect("a caret"), i.text_bounds().expect("drawn"))
    });
    assert_eq!(head, 5);
    assert!(caret.top() - text_box.top() < px(8.), "caret left the clicked row: {caret:?} in {text_box:?}");
}
