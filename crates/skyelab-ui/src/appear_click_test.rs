//! A row's fade-in ending between a press and its release must not drop the click: the row's controls keep their
//! element state (GPUI's pending press) whether or not the fade still runs.

use crate::{Button, motion};
use gpui::{
    InteractiveElement as _, IntoElement as _, Modifiers, MouseButton,
    MouseDownEvent, MouseUpEvent, ParentElement as _, Styled as _, TestAppContext, div,
};
use std::cell::Cell;
use std::rc::Rc;

struct Row {
    since: Option<motion::Appeared>,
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
            .child(motion::appear_since(button.into_any_element(), self.since, motion::Appeared::now(cx), "appear"))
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
        since: Some(motion::Appeared::now(cx)),
        clicks: clicks.clone(),
    });
    cx.run_until_parked();
    let at = cx.debug_bounds("send").expect("the button is drawn").center();
    let (button, modifiers) = (MouseButton::Left, Modifiers::none());
    cx.simulate_event(MouseDownEvent { position: at, modifiers, button, click_count: 1, first_mouse: false });
    // The fade ends on its own clock by the release: the test clock moves, real time barely does.
    cx.executor().advance_clock(motion::FADE_FAST * 4);
    row.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    cx.simulate_event(MouseUpEvent { position: at, modifiers, button, click_count: 1 });
    cx.run_until_parked();
    assert_eq!(clicks.get(), 1, "BUG: the fade ending between press and release dropped the click");
}

/// The stamp reads the animation's clock: it ages when the test clock moves, though almost no real time passes. One
/// read from `Instant::now()` would stay at zero here and only age on a slow machine.
#[gpui::test]
fn a_stamp_ages_with_the_animation_clock(cx: &mut TestAppContext) {
    let at = cx.update(|cx| motion::Appeared::now(cx));
    cx.executor().advance_clock(std::time::Duration::from_secs(5));
    let later = cx.update(|cx| motion::Appeared::now(cx));
    assert!(later.since(at) >= std::time::Duration::from_secs(5), "{:?}", later.since(at));
    assert_eq!(at.since(later), std::time::Duration::ZERO);
}
