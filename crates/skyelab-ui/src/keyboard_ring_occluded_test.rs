use gpui::{
    AnyView, AppContext as _, Context, InteractiveElement as _, IntoElement, Modifiers,
    ParentElement as _, Render, Styled as _, TestAppContext, VisualTestContext, Window, div, point, px,
};
use crate::{Button, test_support, window_root};

struct InDialog;
impl Render for InDialog {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().relative().child(
            div().absolute().size_full().p_4().gap_2().flex().occlude()
                .child(Button::new("first").label("First"))
                .child(Button::new("second").label("Second")),
        )
    }
}

fn ring(cx: &mut VisualTestContext) -> bool {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.debug_bounds("focus-ring").is_some()
}

#[gpui::test]
fn a_press_inside_an_occluding_layer_ends_keyboard_mode(cx: &mut TestAppContext) {
    test_support::setup(cx);
    let (_, cx) = cx.add_window_view(|window, cx| window_root(AnyView::from(cx.new(|_| InDialog)), window, cx));
    cx.update(|window, _| window.activate_window());
    cx.simulate_keystrokes("tab");
    cx.run_until_parked();
    assert!(ring(cx), "precondition: Tab shows the ring");
    cx.simulate_click(point(px(300.), px(200.)), Modifiers::none());
    cx.run_until_parked();
    assert!(!ring(cx), "RING_KEPT: a mouse press inside an occluding layer left keyboard mode on");
}
