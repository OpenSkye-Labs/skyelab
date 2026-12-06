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
    // The field's own buttons (Saved views, the project filter) come before the list.
    press_until(cx, "tab", |n| row_no(n).is_some());
    let row = named(cx);
    assert_eq!(row_no(&row), Some(17), "Tab didn't enter on the shown thread's row: {row:?}"); // newest first
    cx.simulate_keystrokes("tab");
    let after = named(cx);
    assert!(row_no(&after).is_none(), "a second Tab stayed in the list: {after:?}");
    cx.simulate_keystrokes("shift-tab");
    assert_eq!(named(cx), row, "Shift-Tab came back to another row");
    // The roving position: back into the list lands on the row the arrows last moved to, not the shown thread's.
    cx.simulate_keystrokes("down down tab");
    assert!(row_no(&named(cx)).is_none(), "Tab didn't leave the list");
    cx.simulate_keystrokes("shift-tab");
    assert_eq!(row_no(&named(cx)), Some(15), "Shift-Tab didn't come back to the row the arrows reached");
}

#[gpui::test]
fn arrows_move_between_rows_past_the_drawn_range_and_return_opens(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(30, cx);
    press_until(cx, "tab", |n| n == "Search threads");
    cx.simulate_keystrokes("down");
    assert_eq!(row_no(&named(cx)), Some(29), "Down from the search field");
    for _ in 0..28 {
        cx.simulate_keystrokes("down");
    }
    assert_eq!(row_no(&named(cx)), Some(1), "Down didn't reach rows below the drawn range (named() checks in view)");
    cx.simulate_keystrokes("up");
    assert_eq!(row_no(&named(cx)), Some(2));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let title = r.ws.read_with(cx, |ws, _| ws.current_thread()).map(|v| v.read_with(cx, |v, _| v.title().to_string()));
    assert_eq!(title.as_deref(), Some("Thread number 2"), "Return opened the row");
    // As a click does, opening the thread moves the focus to its prompt; back in the list, its row is current.
    assert_eq!(named(cx), "Message prompt");
    assert_eq!(row_no(&press_until(cx, "shift-tab", |n| row_no(n).is_some())), Some(2));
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
        .filter(|s| s.label().is_some_and(|l| l.starts_with("Thread number")))
        .collect();
    assert_eq!(rows.len(), 3, "every row is a node: {:?}", rows.iter().map(|r| (r.role(), r.label().map(str::to_owned))).collect::<Vec<_>>());
    assert!(rows.iter().all(|r| r.selected().is_some()), "every row reports its selected state");
    // An AX Focus request lands on any node with a tracked focus handle (GPUI), so each row must track one.
    assert!(rows.iter().all(|r| r.focused().is_some()), "a row offers no focus to Accessibility");
    let (sidebar, ix) = _r.ws.read_with(cx, |ws, cx| {
        let s = ws.sidebar.clone();
        let ix = (0..s.read(cx).list.item_count()).find(|&ix| {
            s.read(cx).row_focus(ix).is_some() && s.read(cx).label_at(ix).is_some_and(|l| l == "Thread number 1")
        });
        (s, ix.expect("row 1's entry"))
    });
    let h = sidebar.read_with(cx, |s, _| s.row_focus(ix).expect("a handle"));
    cx.update(|window, cx| window.focus(&h, cx));
    assert!(stop(cx).expect("a stop").name.contains("Thread number 1"));
}

#[gpui::test]
fn tab_enters_on_the_current_row_while_it_is_scrolled_out(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(60, cx);
    let shown = r.ws.read_with(cx, |ws, cx| ws.sidebar.read(cx).sections.iter().flat_map(|s| &s.items).nth(2).map(|i| i.id.clone()));
    let id: i64 = shown.expect("a 3rd row").trim_start_matches("thread-").parse().expect("thread id");
    r.open(id, cx);
    let sidebar = r.ws.read_with(cx, |ws, _| ws.sidebar.clone());
    sidebar.update(cx, |s, cx| {
        let last = s.list.item_count() - 1;
        s.list.scroll_to(gpui::ListOffset { item_ix: last, offset_in_item: gpui::px(0.) });
        cx.notify();
    });
    cx.run_until_parked();
    let drawn = sidebar.read_with(cx, |s, _| {
        (0..s.list.item_count()).any(|ix| s.label_at(ix).is_some_and(|l| l == "Thread number 57") && s.list.bounds_for_item(ix).is_some())
    });
    assert!(!drawn, "the current row is still drawn: the case needs it scrolled out");
    press_until(cx, "tab", |n| n == "Search threads");
    let row = press_until(cx, "tab", |n| row_no(n).is_some() || n == "Check for updates");
    assert_eq!(row_no(&row), Some(57), "Tab didn't enter on the current row: {row:?}");
}

#[gpui::test]
fn settled_sits_below_the_list_and_the_arrows_reach_it(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(30, cx);
    let ids: Vec<i64> = r.ws.read_with(cx, |ws, cx| {
        let items = ws.sidebar.read(cx).sections.iter().flat_map(|s| &s.items);
        items.take(3).map(|i| i.id.trim_start_matches("thread-").parse().expect("thread id")).collect()
    });
    {
        let s = r.f.store.lock().expect("lock");
        ids.iter().for_each(|&id| s.set_thread_settled(id, true).expect("settle"));
    }
    r.reload(cx);
    let side = r.ws.read_with(cx, |ws, _| ws.sidebar.clone());
    side.update(cx, |s, cx| s.toggle(&"Settled".into(), cx));
    cx.run_until_parked();
    // However long the list, Settled isn't one of its lines: it sits pinned under it.
    side.read_with(cx, |s, _| {
        assert_eq!(s.drawn("Settled"), (3, false));
        let listed = (0..s.list.item_count()).filter_map(|ix| s.label_at(ix)).count();
        assert_eq!(listed, 27, "settled rows are drawn outside the scrolling list");
    });
    press_until(cx, "tab", |n| n == "Search threads");
    cx.simulate_keystrokes("down");
    press_until(cx, "down", |n| n == "Settled (3)");
    cx.simulate_keystrokes("down");
    let row = row_no(&named(cx));
    assert!(row.is_some_and(|n| n >= 27), "Down from the Settled head reaches a settled row: {row:?}");
    press_until(cx, "up", |n| n == "Settled (3)");
    cx.simulate_keystrokes("up");
    assert_eq!(row_no(&named(cx)), Some(0), "Up from the Settled head goes back to the list's last row");
}
