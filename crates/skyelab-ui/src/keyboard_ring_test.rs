//! Acceptance (#238.1): a focus ring shown by the keyboard stays while the mouse only moves (as a browser keeps
//! `:focus-visible`), and goes at a mouse press. The kit records each ring it draws under `focus-ring`.

use super::{Button, test_support, window_root};
use gpui::{
    AnyView, AppContext as _, Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _,
    TestAppContext, VisualTestContext, Window, div, point, px,
};

struct Two;

impl Render for Two {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p_4()
            .gap_2()
            .flex()
            .child(Button::new("first").label("First"))
            .child(Button::new("second").label("Second"))
    }
}

fn ring(cx: &mut VisualTestContext) -> bool {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.debug_bounds("focus-ring").is_some()
}

#[gpui::test]
fn the_ring_stays_through_a_mouse_move_and_goes_at_a_press(cx: &mut TestAppContext) {
    test_support::setup(cx);
    let (_, cx) = cx.add_window_view(|window, cx| window_root(AnyView::from(cx.new(|_| Two)), window, cx));
    cx.update(|window, _| window.activate_window());
    cx.simulate_keystrokes("tab");
    cx.run_until_parked();
    assert!(cx.update(|window, cx| window.focused(cx).is_some()), "precondition: Tab focused a button");
    assert!(ring(cx), "precondition: Tab shows the ring");
    cx.simulate_mouse_move(point(px(300.), px(200.)), None, Modifiers::none());
    cx.run_until_parked();
    assert!(ring(cx), "RING_LOST: moving the mouse hid the ring while the focus stayed");
    cx.simulate_click(point(px(300.), px(200.)), Modifiers::none());
    cx.run_until_parked();
    assert!(!ring(cx), "a mouse press ends keyboard mode: no ring");
}
