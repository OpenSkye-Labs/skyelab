//! The modal key guard (#230) leaves a menu opened inside a modal alone: the menu draws in a deferred layer, outside
//! the modal's element, and still has to take Down and Return.

use crate::{self as ui, Button, FocusTrapExt as _, PopupMenuItem};
use gpui::{
    AppContext as _, Context, FocusHandle, IntoElement, ParentElement as _, Render, Role, Styled as _,
    TestAppContext, VisualTestContext, Window, div,
};
use crate::test_support::snapshots;
use std::{cell::RefCell, rc::Rc};

struct Harness {
    picks: Rc<RefCell<Vec<&'static str>>>,
    trap: FocusHandle,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let picks = self.picks.clone();
        div().size_full().p_4().child(
            div().modal_trap("modal", &self.trap).child(Button::new("trigger").label("Pick").dropdown_menu(
                move |menu, _, _| {
                    let picks = picks.clone();
                    menu.item(PopupMenuItem::new("Alpha").on_click(move |_, _, _| picks.borrow_mut().push("alpha")))
                },
            )),
        )
    }
}

fn menus(vcx: &mut VisualTestContext) -> usize {
    vcx.update(|window, _| snapshots(window))
        .iter()
        .filter(|s| s.role() == Some(Role::Menu) && s.visible())
        .count()
}

#[gpui::test]
fn a_menu_opened_inside_a_modal_keeps_its_keys(cx: &mut TestAppContext) {
    ui::button_test::setup(cx);
    let picks = Rc::new(RefCell::new(Vec::new()));
    let content = cx.update(|cx| {
        let picks = picks.clone();
        cx.new(|cx| Harness { picks, trap: cx.focus_handle() })
    });
    let (_, vcx) = cx.add_window_view(move |window, cx| ui::window_root(content.clone().into(), window, cx));
    vcx.run_until_parked();
    vcx.simulate_keystrokes("tab enter");
    vcx.run_until_parked();
    assert_eq!(menus(vcx), 1, "precondition: Return on the modal's trigger opens its menu");
    vcx.simulate_keystrokes("down enter");
    vcx.run_until_parked();
    assert_eq!(*picks.borrow(), ["alpha"], "the menu drawn outside the modal's element takes Down and Return");
}
