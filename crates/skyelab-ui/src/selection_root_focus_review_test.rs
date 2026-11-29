//! Review probe: a press on blank space doesn't take the focus from the focused element.
use super::selection_rig::{at, bare_window, click, column};
use gpui::{
    FocusHandle, InteractiveElement as _, IntoElement as _, Styled as _, TestAppContext, div, px,
};
use std::{cell::RefCell, rc::Rc};

#[gpui::test]
fn a_press_on_blank_space_keeps_the_focused_element(cx: &mut TestAppContext) {
    let focus: Rc<RefCell<Option<FocusHandle>>> = Rc::default();
    let slot = focus.clone();
    let vcx = bare_window(cx, move |_, cx| {
        let handle = slot
            .borrow_mut()
            .get_or_insert_with(|| cx.focus_handle())
            .clone();
        column(vec![
            div().track_focus(&handle).h(px(30.)).into_any_element(),
            div()
                .debug_selector(|| "blank".into())
                .h(px(60.))
                .into_any_element(),
        ])
    });
    let handle = focus.borrow().clone().expect("the page was drawn");
    vcx.update(|window, cx| window.focus(&handle, cx));
    vcx.run_until_parked();
    let p = at(vcx, "blank", 0.5, 0.5);
    click(vcx, p, 1, false);
    let kept = vcx.update(|window, _| handle.is_focused(window));
    assert!(kept, "a press on blank space took the focus away");
}

#[gpui::test]
fn with_nothing_focused_cmd_c_still_copies_our_selection(cx: &mut TestAppContext) {
    use super::selection_rig::{copy, drag, ours};
    let vcx = bare_window(cx, |_, _| column(vec![ours("text", "Copied with nothing focused")]));
    let (from, to) = (at(vcx, "text", 0.0, 0.5), at(vcx, "text", 0.98, 0.5));
    drag(vcx, from, to);
    assert!(copy(vcx).contains("nothing focused"), "cmd-c reached no copy");
}
