//! Review probe: a press on our text keeps a focusable page's key bindings working.
use super::selection_rig::{at, column, drag, ours, window};
use gpui::{
    FocusHandle, InteractiveElement as _, IntoElement as _, KeyBinding, ParentElement as _,
    Styled as _, TestAppContext, div,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

gpui::actions!(selection_focus_probe, [Probe]);

#[gpui::test]
fn a_press_on_our_text_keeps_the_pages_bindings(cx: &mut TestAppContext) {
    let focus: Rc<RefCell<Option<FocusHandle>>> = Rc::default();
    let hits = Rc::new(Cell::new(0usize));
    let (slot, seen) = (focus.clone(), hits.clone());
    let vcx = window(cx, move |_, cx| {
        let handle = slot
            .borrow_mut()
            .get_or_insert_with(|| cx.focus_handle())
            .clone();
        let seen = seen.clone();
        div()
            .key_context("ProbePage")
            .track_focus(&handle)
            .size_full()
            .on_action(move |_: &Probe, _, _| seen.set(seen.get() + 1))
            .child(column(vec![ours("text", "Text on a focusable page")]))
            .into_any_element()
    });
    vcx.update(|_, cx| cx.bind_keys([KeyBinding::new("cmd-k", Probe, Some("ProbePage"))]));
    let (from, to) = (at(vcx, "text", 0.0, 0.5), at(vcx, "text", 0.98, 0.5));
    drag(vcx, from, to);
    vcx.simulate_keystrokes("cmd-k");
    assert_eq!(hits.get(), 1, "the page's binding stopped matching after a press on our text");
}
