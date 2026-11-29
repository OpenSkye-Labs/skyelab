//! Review probe, 8g-1: on macOS ctrl-c is the shell's interrupt, never Copy. A window selection must not take it from
//! a focused terminal (skyelab-terminal sends ^C from its key-down listener; its copy key there is cmd-c).

use super::selection_rig::{at, column, drag, ours, ours_selected, window};
use gpui::{
    FocusHandle, InteractiveElement as _, IntoElement as _, KeyDownEvent, Styled as _,
    TestAppContext, div, px,
};
use std::{cell::RefCell, rc::Rc};

#[cfg(target_os = "macos")]
#[gpui::test]
fn ctrl_c_in_a_focused_terminal_reaches_it_while_text_is_selected(cx: &mut TestAppContext) {
    let focus: Rc<RefCell<Option<FocusHandle>>> = Rc::default();
    let keys: Rc<RefCell<Vec<(bool, String)>>> = Rc::default();
    let (slot, seen) = (focus.clone(), keys.clone());
    let vcx = window(cx, move |_, cx| {
        let handle = slot
            .borrow_mut()
            .get_or_insert_with(|| cx.focus_handle())
            .clone();
        let seen = seen.clone();
        column(vec![
            ours("text", "Text selected in an agent reply"),
            div()
                .key_context("Terminal")
                .track_focus(&handle)
                .on_key_down(move |e: &KeyDownEvent, _, _| {
                    seen.borrow_mut()
                        .push((e.keystroke.modifiers.control, e.keystroke.key.clone()))
                })
                .w(px(200.))
                .h(px(80.))
                .into_any_element(),
        ])
    });
    let (from, to) = (at(vcx, "text", 0.0, 0.5), at(vcx, "text", 0.98, 0.5));
    drag(vcx, from, to);
    assert!(
        ours_selected(vcx).contains("agent reply"),
        "the drag selected the reply text"
    );
    let handle = focus.borrow().clone().expect("the terminal was drawn");
    vcx.update(|window, cx| window.focus(&handle, cx));
    vcx.run_until_parked();
    vcx.simulate_keystrokes("ctrl-c");
    let got = keys.borrow().clone();
    assert!(
        got.iter().any(|(ctrl, key)| *ctrl && key == "c"),
        "ctrl-c never reached the focused terminal (the selection's Copy took it): {got:?}"
    );
}
