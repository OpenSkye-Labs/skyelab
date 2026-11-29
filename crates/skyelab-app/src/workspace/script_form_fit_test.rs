//! #43: the details card's Add project script form fits the card, its Add button is drawn inside the card, Enter in
//! the command field adds the script.

use super::*;
use crate::workspace::layout::ToggleThreadDetails;
use gpui::{Bounds, Pixels, px, size};

/// Where the element with this debug selector was drawn in the last frame. Selectors that carry a label (a row's
/// text) are built at run time, so the string is leaked: a test's few selectors live for the test anyway.
pub(super) fn by_id(cx: &mut VisualTestContext, selector: impl Into<String>) -> Option<Bounds<Pixels>> {
    cx.debug_bounds(Box::leak(selector.into().into_boxed_str()))
}

pub(super) fn inside(outer: Bounds<Pixels>, inner: Bounds<Pixels>) -> bool {
    inner.left() >= outer.left() - px(0.5)
        && inner.right() <= outer.right() + px(0.5)
        && inner.top() >= outer.top() - px(0.5)
        && inner.bottom() <= outer.bottom() + px(0.5)
}

#[gpui::test]
fn the_script_form_fits_the_card_and_enter_adds(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    cx.simulate_resize(size(px(1200.), px(800.)));
    cx.dispatch_action(ToggleThreadDetails);
    cx.run_until_parked();
    thread.update(cx, |t, cx| t.scripts.update(cx, |m, cx| m.set_open(true, cx)));
    cx.run_until_parked();
    let card = cx.debug_bounds("thread-details-card").expect("the card is open");
    let add = by_id(cx, "add-script").expect("the Add button is drawn");
    assert!(inside(card, add), "ADD_OUTSIDE: Add {add:?} is outside the card {card:?}");
    for label in ["script-name", "script-command"] {
        let field = by_id(cx, label).unwrap_or_else(|| panic!("{label} field"));
        assert!(inside(card, field), "FIELD_OUTSIDE: {label} {field:?} runs past the card {card:?}");
    }
    let name = by_id(cx, "script-name").expect("name field");
    cx.simulate_click(name.center(), gpui::Modifiers::none());
    cx.simulate_input("Tests");
    let command = by_id(cx, "script-command").expect("command field");
    cx.simulate_click(command.center(), gpui::Modifiers::none());
    cx.simulate_input("npm test");
    cx.simulate_keystrokes("enter");
    let project = ws.read_with(cx, |ws, _| ws.projects[0].id);
    let store = f.store.clone();
    wait_until(cx, "Enter in the command field adds the script", move |_| {
        store.lock().expect("store").project_scripts(project).expect("scripts").len() == 1
    });
}
