//! A text area in a flex row (the commit message beside its sparkle button) takes the room it is given: it asks
//! for no width of its own when the layout sizes it to its content.

use super::{TextField, TextInput, h_flex};
use gpui::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, Styled as _, TestAppContext, Window, div, px,
};

struct Row {
    input: Entity<TextInput>,
}

impl Render for Row {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(14.));
        h_flex()
            .w(px(300.))
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .debug_selector(|| "area".into())
                    .child(TextField::new(&self.input).small().accessibility_label("Commit message")),
            )
            .child(div().debug_selector(|| "button".into()).size(px(24.)))
    }
}

#[gpui::test]
fn a_text_area_in_a_flex_row_leaves_its_sibling_room(cx: &mut TestAppContext) {
    super::button_test::setup(cx);
    let (_, vcx) = cx.add_window_view(|window, cx| {
        let input = cx.new(|cx| TextInput::new(window, cx).auto_grow(1, 6));
        input.update(cx, |i, cx| i.set_value("fix\nbody", window, cx));
        Row { input }
    });
    vcx.run_until_parked();
    let area = vcx.debug_bounds("area").expect("drawn");
    let button = vcx.debug_bounds("button").expect("drawn");
    assert!(area.right() <= button.left(), "{area:?} runs over {button:?}");
    assert!(button.right() <= px(300.), "the button was pushed out: {button:?}");
}
