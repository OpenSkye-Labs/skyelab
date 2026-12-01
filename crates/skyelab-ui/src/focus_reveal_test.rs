//! #190: Tab or Shift-Tab onto a control scrolled out of its area brings it into view, the way a browser shows a
//! focused element; a mouse focus never scrolls.

use super::{A11yScrollArea as _, Button, TextField, TextInput, test_support};
use gpui::{
    AnyView, Focusable as _, AppContext as _, Bounds, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, Render, ScrollHandle, StatefulInteractiveElement as _,
    Styled as _, TestAppContext, VisualTestContext, Window, div, point, px,
};

const BUTTONS: usize = 30;
/// The text field sits after this button.
const FIELD_AFTER: usize = 20;

struct Page {
    scroll: ScrollHandle,
    input: Entity<TextInput>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            div()
                .id("area")
                .debug_selector(|| "area".into())
                .h(px(220.))
                .w(px(300.))
                .overflow_y_scroll()
                .a11y_scroll_area()
                .track_scroll(&self.scroll)
                .children((0..BUTTONS).map(|i| {
                    let button = div().h(px(40.)).child(
                        Button::new(("b", i))
                            .label(format!("Button {i}"))
                            .debug_selector(move || format!("b{i}")),
                    );
                    if i == FIELD_AFTER {
                        div()
                            .child(button)
                            .child(
                                div()
                                    .debug_selector(|| "field".into())
                                    .h(px(40.))
                                    .child(
                                        TextField::new(&self.input).accessibility_label("Name"),
                                    ),
                            )
                            .into_any_element()
                    } else {
                        button.into_any_element()
                    }
                })),
        )
    }
}

fn page(cx: &mut TestAppContext) -> (Entity<Page>, &mut VisualTestContext) {
    test_support::setup(cx);
    let (root, vcx) = cx.add_window_view(|window, cx| {
        let page = cx.new(|cx| Page {
            scroll: ScrollHandle::new(),
            input: cx.new(|cx| TextInput::new(window, cx)),
        });
        super::window_root(AnyView::from(page), window, cx)
    });
    vcx.update(|window, _| window.activate_window());
    vcx.run_until_parked();
    let page = root.read_with(vcx, |r, _| {
        r.content()
            .clone()
            .downcast::<Page>()
            .expect("the root shows the page")
    });
    (page, vcx)
}

fn bounds(vcx: &mut VisualTestContext, sel: &'static str) -> Bounds<Pixels> {
    vcx.debug_bounds(sel)
        .unwrap_or_else(|| panic!("{sel} is drawn"))
}

fn in_view(vcx: &mut VisualTestContext, sel: &'static str) -> bool {
    let (b, area) = (bounds(vcx, sel), bounds(vcx, "area"));
    b.top() >= area.top() - px(0.5) && b.bottom() <= area.bottom() + px(0.5)
}

fn tab(vcx: &mut VisualTestContext, times: usize, back: bool) {
    for _ in 0..times {
        vcx.simulate_keystrokes(if back { "shift-tab" } else { "tab" });
    }
    vcx.run_until_parked();
}

/// Scrolls the area the way a wheel would leave it (a new offset and a redraw).
fn scroll_to(page: &Entity<Page>, vcx: &mut VisualTestContext, y: Pixels) {
    page.update(vcx, |p, _| p.scroll.set_offset(point(px(0.), y)));
    vcx.update(|window, _| window.refresh());
    vcx.run_until_parked();
}

fn offset(page: &Entity<Page>, vcx: &mut VisualTestContext) -> Pixels {
    page.read_with(vcx, |p, _| p.scroll.offset().y)
}

#[gpui::test]
fn tab_and_shift_tab_bring_the_focused_control_into_view(cx: &mut TestAppContext) {
    let (page, vcx) = page(cx);
    tab(vcx, 1, false);
    assert!(in_view(vcx, "b0"), "the first button starts in view");
    assert!(!in_view(vcx, "b10"), "precondition: button 10 starts below the fold");

    tab(vcx, 10, false);
    assert!(in_view(vcx, "b10"), "Tab onto button 10 scrolls it into view");
    assert!(offset(&page, vcx) < px(0.), "the area scrolled");

    tab(vcx, FIELD_AFTER - 10 + 1, false);
    assert!(in_view(vcx, "field"), "Tab onto the text field scrolls it into view");

    tab(vcx, FIELD_AFTER + 1, true);
    assert!(in_view(vcx, "b0"), "Shift-Tab back to the first button scrolls it back");
}

#[gpui::test]
fn a_mouse_focus_never_scrolls(cx: &mut TestAppContext) {
    let (page, vcx) = page(cx);
    // The text field's top 12 px show at the bottom edge (a button click takes no focus, a field's does).
    scroll_to(&page, vcx, px(-632.));
    let (field, area) = (bounds(vcx, "field"), bounds(vcx, "area"));
    assert!(field.top() < area.bottom() && !in_view(vcx, "field"), "precondition: the field is cut off");
    vcx.simulate_click(point(field.center().x, field.top() + px(5.)), gpui::Modifiers::none());
    vcx.run_until_parked();
    let input = page.read_with(vcx, |p, _| p.input.clone());
    let focused = input.read_with(vcx, |i, cx| i.focus_handle(cx));
    assert!(
        vcx.update(|window, _| focused.is_focused(window)),
        "precondition: the click focused the field"
    );
    assert_eq!(offset(&page, vcx), px(-632.), "a click focuses without scrolling");
}

#[gpui::test]
fn shift_tab_after_a_mouse_focus_still_reveals(cx: &mut TestAppContext) {
    let (page, vcx) = page(cx);
    // Tab to button 0, click the text field (scrolled to it first), wheel button 0 away, Shift-Tab back onto it...
    tab(vcx, 1, false);
    scroll_to(&page, vcx, px(-760.));
    let field = bounds(vcx, "field");
    vcx.simulate_click(point(field.center().x, field.top() + px(10.)), gpui::Modifiers::none());
    vcx.run_until_parked();
    let input = page.read_with(vcx, |p, _| p.input.clone());
    let focused = input.read_with(vcx, |i, cx| i.focus_handle(cx));
    assert!(
        vcx.update(|window, _| focused.is_focused(window)),
        "precondition: the click focused the field"
    );
    // ...button 20, just before the field, is the Shift-Tab target: scroll it out first.
    scroll_to(&page, vcx, px(-1000.));
    assert!(!in_view(vcx, "b20"), "precondition: button 20 is scrolled away");
    tab(vcx, 1, true);
    assert!(in_view(vcx, "b20"), "Shift-Tab after a mouse focus still reveals its target");
}
