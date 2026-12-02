//! #194 (focus part): a focused control stays focused, drawn and named when its list scrolls it wholly out of view,
//! and a Tab from it continues from its place (GPUI's `splice_focusable` keeps the row drawn; docs/gpui/keyboard.md).

use super::focus_rig::{four_turns, named, press_until, rig_with_threads};
use gpui::{ListOffset, TestAppContext};

#[gpui::test]
fn a_focused_reply_button_keeps_its_focus_when_scrolled_out(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(0, cx);
    let view = four_turns(&r, cx);
    press_until(cx, "shift-tab", |n| n == "Copy reply: Turn one's reply.");
    let handle = cx.update(|window, cx| window.focused(cx)).expect("focused");
    // Scroll to the end: turn 1 is far above the view.
    view.read_with(cx, |v, _| {
        let list = v.own_list();
        list.scroll_to(ListOffset { item_ix: list.item_count().saturating_sub(1), offset_in_item: gpui::px(0.) })
    });
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let now = cx.update(|window, cx| window.focused(cx));
    assert_eq!(now.as_ref(), Some(&handle), "the button lost its focus when it scrolled out");
    let composer = view.update_in(cx, |t, window, cx| {
        use gpui::Focusable as _;
        t.prompt.read(cx).focus_handle(cx).is_focused(window)
    });
    assert!(!composer, "the focus landed on the composer: a kept control isn't lost");
    let still = cx.update(|window, cx| crate::ui::test_support::focused_stop(window, cx));
    assert!(
        still.is_some_and(|s| s.name.starts_with("Copy reply")),
        "the kept button isn't drawn as the focused stop"
    );
    cx.simulate_keystrokes("tab");
    let next = named(cx); // revealed and in view
    assert!(next.contains("Fork from turn 1"), "Tab didn't continue from its place: {next:?}");
}

#[gpui::test]
fn a_focused_sidebar_row_keeps_its_focus_when_scrolled_out(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(40, cx);
    press_until(cx, "tab", |n| n == "Search threads");
    cx.simulate_keystrokes("down"); // the first row: thread 39, newest
    assert!(named(cx).contains("Thread number 39"), "precondition: the first row has the focus");
    let handle = cx.update(|window, cx| window.focused(cx)).expect("focused");
    let sidebar = r.ws.read_with(cx, |ws, _| ws.sidebar.clone());
    sidebar.read_with(cx, |s, _| s.list.scroll_to(ListOffset { item_ix: 35, offset_in_item: gpui::px(0.) }));
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert_eq!(cx.update(|window, cx| window.focused(cx)).as_ref(), Some(&handle));
    cx.simulate_keystrokes("tab");
    let next = named(cx);
    assert!(!next.contains("Thread number"), "Tab from the kept row stayed in the list: {next:?}");
}
