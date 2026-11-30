//! Review fix (#97): Shift+F10 opens the selected row's menu under that row, also once the list is scrolled.

use super::tree_view_test::open;
use crate::ui::test_support::snapshots;

#[gpui::test]
fn the_keyboard_menu_opens_under_the_selected_row_when_scrolled(cx: &mut gpui::TestAppContext) {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().canonicalize().expect("canon");
    for i in 0..300 {
        std::fs::write(root.join(format!("f{i:03}.txt")), "").expect("write");
    }
    let (o, cx) = open(root, cx);
    for _ in 0..200 {
        cx.simulate_keystrokes("down");
    }
    // Back up off the window's bottom edge, where the menu would rightly flip above the row to fit.
    for _ in 0..20 {
        cx.simulate_keystrokes("up");
    }
    cx.run_until_parked();
    let row = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some("f179.txt") && s.visible())
        .expect("the selected row on screen")
        .bounds();
    assert!(
        o.tree
            .read_with(cx, |t, _| t.scroll.0.borrow().base_handle.offset().y)
            < gpui::px(-1000.),
        "the list scrolled"
    );
    cx.simulate_keystrokes("shift-f10");
    cx.run_until_parked();
    let item = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some("Copy path") && s.visible())
        .expect("the menu")
        .bounds();
    let gap = item.top() - row.bottom();
    assert!(
        gap >= gpui::px(-1.) && gap < gpui::px(60.),
        "MENU_MISPLACED: row {row:?}, menu item {item:?}"
    );
}
