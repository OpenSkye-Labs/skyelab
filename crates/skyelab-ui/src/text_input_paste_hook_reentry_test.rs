//! The paste hook can edit its own field (6c-1 plan, question 5: the composer's hook puts an unattachable long
//! paste in with `replace` and returns true), as gpui-component's hook can.

use super::text_area_harness::cmd;
use crate::{self as ui, TextField, TextInput};
use gpui::{
    App, AppContext as _, ClipboardItem, Context, Entity, Focusable as _, IntoElement,
    ParentElement as _, Render, Styled as _, TestAppContext, Window, div, px,
};
use std::{cell::RefCell, rc::Rc};

struct View {
    input: Entity<TextInput>,
}

impl Render for View {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(14.));
        let input = self.input.clone();
        div().size_full().child(div().w(px(200.)).child(TextField::new(&self.input).on_paste(
            move |item: &ClipboardItem, window: &mut Window, cx: &mut App| {
                let Some(text) = item.text() else {
                    return false;
                };
                input.update(cx, |i, cx| i.replace(text, window, cx));
                true
            },
        )))
    }
}

#[gpui::test]
fn a_paste_hook_can_put_the_text_in_itself(cx: &mut TestAppContext) {
    ui::button_test::setup(cx);
    let made: Rc<RefCell<Option<Entity<TextInput>>>> = Rc::default();
    let out = made.clone();
    let (_, vcx) = cx.add_window_view(move |window, cx| {
        let input = cx.new(|cx| TextInput::new(window, cx).auto_grow(2, 6));
        *out.borrow_mut() = Some(input.clone());
        let view = cx.new(|_| View { input });
        ui::window_root(view.into(), window, cx)
    });
    let input = made.take().expect("made with the window");
    vcx.update(|window, _| window.activate_window());
    vcx.run_until_parked();
    let focus = input.read_with(vcx, |i, cx| i.focus_handle(cx));
    vcx.update(|window, cx| window.focus(&focus, cx));
    vcx.run_until_parked();
    vcx.write_to_clipboard(ClipboardItem::new_string("abc".into()));
    vcx.simulate_keystrokes(&cmd("v"));
    vcx.run_until_parked();
    assert_eq!(input.read_with(vcx, |i, _| i.value().to_string()), "abc");
}
