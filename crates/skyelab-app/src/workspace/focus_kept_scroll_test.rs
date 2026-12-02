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

/// #221: at the thread's true end (the composer's room below the last row), the kept row was painted in that room,
/// like a new reply at the end of the thread, and reported there to Accessibility. It stays focused but out of view.
#[gpui::test]
fn a_kept_reply_button_isnt_painted_at_the_end_of_the_thread(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(0, cx);
    let view = four_turns(&r, cx);
    press_until(cx, "shift-tab", |n| n == "Copy reply: Turn one's reply.");
    let handle = cx.update(|window, cx| window.focused(cx)).expect("focused");
    view.read_with(cx, |v, _| v.own_list().scroll_to_end()); // as the wheel does, to the end
    end_drawn(cx);
    assert_eq!(cx.update(|window, cx| window.focused(cx)).as_ref(), Some(&handle), "precondition: still focused");
    let list = view.read_with(cx, |v, _| v.own_list().viewport_bounds());
    let window = cx.update(|window, _| gpui::Bounds::new(gpui::point(gpui::px(0.), gpui::px(0.)), window.viewport_size()));
    let kept = cx.update(|window, cx| crate::ui::test_support::focused_stop(window, cx)).expect("the kept stop");
    assert!(kept.name.starts_with("Copy reply"), "precondition: {kept:?}");
    assert!(
        !list.intersects(&kept.bounds) && !window.intersects(&kept.bounds),
        "the kept {:?} is drawn at {:?}, inside the list {list:?} or the window",
        kept.name,
        kept.bounds
    );
}

/// Draws a `scroll_to_end`: its end anchor resolves in layout, so the kept row is decided again on the next frame.
fn end_drawn(cx: &mut gpui::VisualTestContext) {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
}

#[gpui::test]
fn a_focused_row_in_view_stays_painted_after_scroll_to_end(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(0, cx);
    let view = four_turns(&r, cx);
    press_until(cx, "shift-tab", |n| n.contains("Fork from turn 4"));
    view.read_with(cx, |v, _| v.own_list().scroll_to_end());
    end_drawn(cx);
    let list = view.read_with(cx, |v, _| v.own_list().viewport_bounds());
    let stop = cx.update(|window, cx| crate::ui::test_support::focused_stop(window, cx)).expect("the focused stop");
    assert!(list.intersects(&stop.bounds), "the focused {:?} is drawn at {:?}, outside the list {list:?}", stop.name, stop.bounds);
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
