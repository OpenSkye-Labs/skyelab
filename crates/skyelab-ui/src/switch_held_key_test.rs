//! A Switch that gets the focus while Return is still held (auto-repeat) must not flip when the key is released.
use gpui::{
    Context, FocusHandle, IntoElement, ParentElement as _, Render, Styled as _,
    TestAppContext, Window, div,
};
use crate::Switch;
use std::{cell::RefCell, rc::Rc};

struct Panel {
    switch: FocusHandle,
    seen: Rc<RefCell<Vec<bool>>>,
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let seen = self.seen.clone();
        div().p_4().child(
            Switch::new("share-on-tailnet")
                .track_focus(&self.switch)
                .accessibility_label("Share this machine on my tailnet")
                .checked(false)
                .on_click(move |v, _, _| seen.borrow_mut().push(*v)),
        )
    }
}

fn enter(cx: &mut gpui::VisualTestContext) -> gpui::Keystroke {
    cx.update(|_, cx| gpui::Keystroke::parse_with_os("enter", cx.platform_info().os).expect("parses"))
}

#[gpui::test]
fn a_held_return_never_flips_a_newly_focused_switch(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::install_theme(cx).expect("the bundled themes parse");
        crate::bind_keys(cx);
    });
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = seen.clone();
    let (view, cx) = cx.add_window_view(move |_, cx| Panel { switch: cx.focus_handle(), seen: s });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    cx.update(|window, cx| {
        let h = view.read(cx).switch.clone();
        h.focus(window, cx);
    });
    cx.run_until_parked();
    let key = enter(cx);
    cx.simulate_event(gpui::KeyDownEvent { keystroke: key.clone(), is_held: true, prefer_character_input: false });
    cx.simulate_event(gpui::KeyUpEvent { keystroke: key.clone() });
    cx.run_until_parked();
    assert!(seen.borrow().is_empty(), "HELD_TOGGLE: a held Return's release flipped the switch: {:?}", seen.borrow());
    cx.simulate_event(gpui::KeyDownEvent { keystroke: key.clone(), is_held: false, prefer_character_input: false });
    cx.simulate_event(gpui::KeyUpEvent { keystroke: key });
    cx.run_until_parked();
    assert_eq!(*seen.borrow(), [true], "precondition: a fresh press flips the focused switch");
}
