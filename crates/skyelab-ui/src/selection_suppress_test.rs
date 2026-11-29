//! Own UI kit, stage 8g-1, criterion 3: a drag that starts on a `ui::Button` or in a `ui::TextInput` selects no text
//! on either engine, though it moves across the text.

use super::selection_rig::{
    at, column, drag, ours, ours_selected, theirs, theirs_selected, window,
};
use crate::ui::{Button, TextField, TextInput};
use gpui::{
    AnyElement, AppContext as _, InteractiveElement as _, IntoElement as _, ParentElement as _,
    Styled as _, TestAppContext, div, px,
};

fn row(control: AnyElement, text: AnyElement) -> AnyElement {
    div()
        .flex()
        .gap_2()
        .child(control)
        .child(text)
        .into_any_element()
}

fn button() -> AnyElement {
    div()
        .debug_selector(|| "control".into())
        .child(Button::new("press").label("Press").on_click(|_, _, _| {}))
        .into_any_element()
}

#[gpui::test]
fn a_press_on_a_button_starts_no_selection_in_ours(cx: &mut TestAppContext) {
    let vcx = window(cx, |_, _| {
        column(vec![row(button(), ours("text", "Text beside the button"))])
    });
    let (from, to) = (at(vcx, "control", 0.5, 0.5), at(vcx, "text", 0.9, 0.5));
    drag(vcx, from, to);
    assert_eq!(ours_selected(vcx), "", "a button press selected our text");
}

#[gpui::test]
fn a_press_on_a_button_starts_no_selection_in_theirs(cx: &mut TestAppContext) {
    let vcx = window(cx, |_, _| {
        column(vec![row(
            button(),
            theirs("text", "Text beside the button"),
        )])
    });
    let (from, to) = (at(vcx, "control", 0.5, 0.5), at(vcx, "text", 0.9, 0.5));
    drag(vcx, from, to);
    assert_eq!(
        theirs_selected(vcx),
        "",
        "a button press selected gpui-base's text"
    );
}

#[gpui::test]
fn a_press_in_a_text_input_starts_no_selection(cx: &mut TestAppContext) {
    let input = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot = input.clone();
    let vcx = window(cx, move |window, cx| {
        let field = slot
            .borrow_mut()
            .get_or_insert_with(|| cx.new(|cx| TextInput::new(window, cx).placeholder("Type")))
            .clone();
        column(vec![
            div()
                .debug_selector(|| "control".into())
                .w(px(140.))
                .child(TextField::new(&field))
                .into_any_element(),
            ours("text", "Text below the field"),
            theirs("theirs", "Their text below the field"),
        ])
    });
    let (from, to) = (at(vcx, "control", 0.5, 0.5), at(vcx, "theirs", 0.9, 0.5));
    drag(vcx, from, to);
    assert_eq!(
        ours_selected(vcx),
        "",
        "a drag from the field selected our text"
    );
    assert_eq!(
        theirs_selected(vcx),
        "",
        "a drag from the field selected gpui-base's text"
    );
}

#[gpui::test]
fn a_press_on_a_button_over_the_text_starts_no_selection(cx: &mut TestAppContext) {
    // The app's case: a row's button drawn over selectable text (the timeline's copy buttons).
    for engine in [ours as fn(&'static str, &'static str) -> AnyElement, theirs] {
        let vcx = window(cx, move |_, _| {
            column(vec![
                div()
                    .relative()
                    .child(engine("text", "Text under a button that sits over it"))
                    .child(div().absolute().top_0().left(px(40.)).child(button()))
                    .into_any_element(),
            ])
        });
        let (from, to) = (at(vcx, "control", 0.5, 0.5), at(vcx, "text", 0.95, 0.5));
        drag(vcx, from, to);
        let got = format!("{}{}", ours_selected(vcx), theirs_selected(vcx));
        assert_eq!(
            got, "",
            "a press on the button over the text selected {got:?}"
        );
    }
}
