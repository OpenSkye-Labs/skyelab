//! A row's fade-in ending between a press and its release must not drop the click: the row's controls keep their
//! element state (GPUI's pending press) whether or not the fade still runs.

use crate::{Button, motion};
use gpui::{
    InteractiveElement as _, IntoElement as _, Modifiers, MouseButton,
    MouseDownEvent, MouseUpEvent, ParentElement as _, Styled as _, TestAppContext, div,
};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

struct Row {
    since: Option<Instant>,
    clicks: Rc<Cell<usize>>,
}

impl gpui::Render for Row {
    fn render(&mut self, _: &mut gpui::Window, cx: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
        let clicks = self.clicks.clone();
        let button = div().debug_selector(|| "send".into()).child(
            Button::new("send")
                .label("Send")
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
        );
        div()
            .size_full()
            .child(motion::appear_since(button.into_any_element(), self.since, cx.background_executor().now(), "appear"))
    }
}

#[gpui::test]
fn a_press_during_the_fade_clicks_when_released_after_it(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::install_theme(cx).expect("every theme file parses");
        cx.set_reduce_motion(false);
    });
    let clicks = Rc::new(Cell::new(0));
    let (row, cx) = cx.add_window_view(|_, cx| Row {
        since: Some(cx.background_executor().now()),
        clicks: clicks.clone(),
    });
    cx.run_until_parked();
    let at = cx.debug_bounds("send").expect("the button is drawn").center();
    let (button, modifiers) = (MouseButton::Left, Modifiers::none());
    cx.simulate_event(MouseDownEvent { position: at, modifiers, button, click_count: 1, first_mouse: false });
    // The fade is over by the release (as after FADE_FAST * 3 on the executor's clock).
    row.update(cx, |r, cx| {
        r.since = None;
        cx.notify();
    });
    cx.run_until_parked();
    cx.simulate_event(MouseUpEvent { position: at, modifiers, button, click_count: 1 });
    cx.run_until_parked();
    assert_eq!(clicks.get(), 1, "BUG: the fade ending between press and release dropped the click");
}
