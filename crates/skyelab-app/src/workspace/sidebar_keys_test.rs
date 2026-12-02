//! #208: the sidebar's thread list is one roving Tab stop (Zed's and the list/tree pattern; approved over T3's
//! row-per-stop so Tab stays usable with dozens of threads). Tab enters on the current row, Up and Down move between
//! rows (past the drawn range too), Return opens, the menu key and Shift-F10 open the row's menu, and every row stays
//! in the accessibility tree with its selected state; an Accessibility focus request on a row focuses it.

use super::focus_rig::{named, press_until, rig_with_threads, stop};
use gpui::TestAppContext;

fn row_no(name: &str) -> Option<usize> {
    name.split("Thread number ")
        .nth(1)
        .and_then(|t| t.split(|c: char| !c.is_ascii_digit()).next())
        .and_then(|d| d.parse().ok())
}

#[gpui::test]
fn the_list_is_one_stop_that_enters_on_the_current_row(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(30, cx);
    let shown = r.ws.read_with(cx, |ws, cx| ws.sidebar.read(cx).sections.iter().flat_map(|s| &s.items).nth(12).map(|i| i.id.clone()));
    let id: i64 = shown.expect("a 13th row").trim_start_matches("thread-").parse().expect("thread id");
    r.open(id, cx);
    press_until(cx, "tab", |n| n == "Search threads");
    cx.simulate_keystrokes("tab");
    let row = named(cx);
    assert_eq!(row_no(&row), Some(17), "Tab didn't enter on the shown thread's row: {row:?}"); // newest first
    cx.simulate_keystrokes("tab");
    let after = named(cx);
    assert!(row_no(&after).is_none(), "a second Tab stayed in the list: {after:?}");
    cx.simulate_keystrokes("shift-tab");
    assert_eq!(named(cx), row, "Shift-Tab came back to another row");
}

#[gpui::test]
fn arrows_move_between_rows_past_the_drawn_range_and_return_opens(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(30, cx);
    press_until(cx, "tab", |n| n == "Search threads");
    cx.simulate_keystrokes("down");
    assert_eq!(row_no(&named(cx)), Some(29), "Down from the search field");
    for _ in 0..27 {
        cx.simulate_keystrokes("down");
    }
    assert_eq!(row_no(&named(cx)), Some(1), "Down didn't reach rows below the drawn range (named() checks in view)");
    cx.simulate_keystrokes("up");
    assert_eq!(row_no(&named(cx)), Some(2));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let title = r.ws.read_with(cx, |ws, _| ws.current_thread()).map(|v| v.read_with(cx, |v, _| v.title().to_string()));
    assert_eq!(title.as_deref(), Some("Thread number 2"), "Return opened the row");
    press_until(cx, "up", |n| row_no(n) == Some(29));
    cx.simulate_keystrokes("up");
    assert_eq!(named(cx), "Search threads", "Up from the first row goes back to the field");
}

#[gpui::test]
fn shift_f10_opens_the_focused_rows_menu(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(3, cx);
    press_until(cx, "tab", |n| n == "Search threads");
    cx.simulate_keystrokes("down shift-f10");
    cx.run_until_parked();
    let labels: Vec<String> = cx
        .update(|window, _| crate::ui::test_support::snapshots(window))
        .into_iter()
        .filter_map(|s| s.label().map(str::to_owned))
        .collect();
    assert!(labels.iter().any(|l| l.starts_with("Snooze")), "no row menu with Snooze: {labels:?}");
    let _ = r;
}

#[gpui::test]
fn every_row_stays_in_the_tree_and_an_accessibility_focus_focuses_one(cx: &mut TestAppContext) {
    let (_r, cx) = rig_with_threads(3, cx);
    let rows: Vec<_> = cx
        .update(|window, _| crate::ui::test_support::snapshots(window))
        .into_iter()
        .filter(|s| s.label().is_some_and(|l| l.contains("Thread number")))
        .collect();
    assert_eq!(rows.len(), 3, "every row is a node");
    assert!(rows.iter().all(|r| r.selected().is_some()), "every row reports its selected state");
    let row = rows.into_iter().find(|s| s.label().is_some_and(|l| l.contains("Thread number 1"))).expect("row 1");
    cx.update(|window, cx| crate::ui::test_support::a11y_focus(window, &row, cx));
    cx.run_until_parked();
    assert!(stop(cx).expect("a stop").name.contains("Thread number 1"));
}
