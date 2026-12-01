//! #168: a right press on a link opens the text's context menu (and AXShowMenu sends one at a reply's centre, which
//! may land on a link); only a left or middle click follows the link.

use super::{TextView, TextViewState};
use gpui::{
    AppContext as _, ClickEvent, Context, Entity, IntoElement, Modifiers, MouseButton,
    ParentElement as _, Render, SharedString, Styled as _, TestAppContext, VisualTestContext,
    Window, div, point, px,
};
use std::sync::{Arc, Mutex};

struct Page {
    state: Entity<TextViewState>,
    opened: Arc<Mutex<Vec<String>>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let opened = self.opened.clone();
        let record =
            move |url: &SharedString, _: &ClickEvent, _: &mut Window, _: &mut gpui::App| {
                opened.lock().expect("unpoisoned").push(url.to_string());
            };
        div()
            .w(px(400.))
            .child(TextView::new(&self.state).on_link_click(record))
    }
}

fn click(vcx: &mut VisualTestContext, button: MouseButton) {
    let at = point(px(20.), px(8.));
    vcx.simulate_mouse_move(at, None, Modifiers::none());
    vcx.simulate_mouse_down(at, button, Modifiers::none());
    vcx.simulate_mouse_up(at, button, Modifiers::none());
    vcx.run_until_parked();
}

#[gpui::test]
fn a_right_press_on_a_link_never_follows_it(cx: &mut TestAppContext) {
    crate::button_test::setup(cx);
    let opened = Arc::new(Mutex::new(Vec::new()));
    let seen = opened.clone();
    let (_, vcx) = cx.add_window_view(move |_, cx| Page {
        state: cx.new(|cx| {
            TextViewState::markdown(
                "[a link across the start of the line](https://example.com)",
                cx,
            )
        }),
        opened: seen,
    });
    vcx.update(|window, _| window.activate_window());
    vcx.run_until_parked();
    click(vcx, MouseButton::Left);
    assert_eq!(
        opened
            .lock()
            .expect("unpoisoned")
            .drain(..)
            .collect::<Vec<_>>(),
        ["https://example.com"],
        "precondition: a left click there follows the link"
    );
    click(vcx, MouseButton::Right);
    assert!(
        opened.lock().expect("unpoisoned").is_empty(),
        "a right press followed the link"
    );
}
