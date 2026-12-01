//! A row control cut off at the top of a `list` whose wrapper also holds a header is revealed on Tab.
use super::{A11yScrollArea as _, Button, test_support};
use gpui::{
    AnyView, AppContext as _, Context, InteractiveElement as _, IntoElement, ListAlignment, ListOffset, ListState,
    ParentElement as _, Render, Styled as _, TestAppContext, Window, div, list, px,
};

struct Page {
    list: ListState,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            div()
                .id("wrap")
                .a11y_list_area(&self.list)
                .flex()
                .flex_col()
                .h(px(260.))
                .w(px(300.))
                .child(div().h(px(40.)).flex_shrink_0())
                .child(
                    list(self.list.clone(), |i, _, _| {
                        div()
                            .h(px(40.))
                            .child(
                                Button::new(("b", i))
                                    .label(format!("Button {i}"))
                                    .debug_selector(move || format!("b{i}")),
                            )
                            .into_any_element()
                    })
                    .flex_1(),
                ),
        )
    }
}

#[gpui::test]
fn a_row_cut_off_under_a_header_in_the_wrapper_is_revealed(cx: &mut TestAppContext) {
    test_support::setup(cx);
    let state = ListState::new(30, ListAlignment::Top, px(100.));
    let s = state.clone();
    let (_root, vcx) = cx.add_window_view(move |window, cx| {
        let page = cx.new(|_| Page { list: s });
        super::window_root(AnyView::from(page), window, cx)
    });
    vcx.update(|window, _| window.activate_window());
    vcx.run_until_parked();
    vcx.simulate_keystrokes("tab");
    vcx.run_until_parked();
    state.scroll_to(ListOffset {
        item_ix: 0,
        offset_in_item: px(20.),
    });
    vcx.update(|window, _| window.refresh());
    vcx.run_until_parked();
    vcx.simulate_keystrokes("tab");
    vcx.run_until_parked();
    vcx.simulate_keystrokes("shift-tab");
    vcx.run_until_parked();
    vcx.run_until_parked();
    let b0 = vcx.debug_bounds("b0").expect("b0 drawn");
    let top = state.viewport_bounds().top();
    assert!(
        b0.top() >= top - px(0.5),
        "LIST_HEADER_BUG: b0 {b0:?} is cut off above the list top {top:?}"
    );
}
