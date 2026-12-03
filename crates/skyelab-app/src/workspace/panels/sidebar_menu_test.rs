//! QA: right-clicking a sidebar thread row opens its menu (Rename, Regenerate title, Pin, Archive, then settle and
//! snooze, then Delete), and the menu's entries act on that thread.

use super::manage_harness::rig;
use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext};

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        window.draw(cx).clear(cx);
    });
}

#[gpui::test]
fn right_click_opens_the_thread_menu_and_pin_pins(cx: &mut TestAppContext) {
    let (r, cx) = rig(cx);
    let id = r.thread("Fix it", cx);
    draw(cx);
    let selector: &'static str = format!("row-thread-{id}").leak();
    let at = cx
        .debug_bounds(selector)
        .expect("the row is drawn")
        .center();
    let before = cx.update(|window, cx| window.focused(cx));
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
    draw(cx);
    let after = cx.update(|window, cx| window.focused(cx));
    assert_ne!(before, after, "the menu takes the focus when it opens");
    let sidebar = r.ws.read_with(cx, |ws, _| ws.sidebar.clone());
    assert!(
        sidebar.read_with(cx, |s, _| s.snooze.open.is_some()),
        "MENU_NOT_DRAWN_BY_THE_SIDEBAR"
    );

    // Down to Pin (the third entry) and Enter.
    cx.simulate_keystrokes("down down down enter");
    draw(cx);
    assert!(
        r.row(id).expect("row").pinned_at.is_some(),
        "MENU_PIN_DIDNT_PIN"
    );
}

/// #253: Delete sits last, behind its own separator, in the danger color; no other row is drawn as danger.
#[gpui::test]
fn delete_is_last_behind_a_separator_in_the_danger_color(cx: &mut TestAppContext) {
    let (r, cx) = rig(cx);
    let id = r.thread("Fix it", cx);
    draw(cx);
    let selector: &'static str = format!("row-thread-{id}").leak();
    let at = cx.debug_bounds(selector).expect("the row is drawn").center();
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
    draw(cx);
    let sidebar = r.ws.read_with(cx, |ws, _| ws.sidebar.clone());
    let rows = sidebar.read_with(cx, |s, cx| {
        let (_, _, menu) = s.snooze.open.as_ref().expect("the menu is open");
        menu.read(cx).rows()
    });
    let n = rows.len();
    assert!(n >= 3, "{rows:?}");
    assert_eq!(rows[n - 1], (Some("Delete".into()), true), "Delete last, in danger: {rows:?}");
    assert_eq!(rows[n - 2].0, None, "a separator above Delete: {rows:?}");
    let named: Vec<_> = rows.iter().filter_map(|(name, _)| name.clone()).collect();
    assert!(named.iter().any(|n| n == "Archive") && named.iter().any(|n| n == "Settle"), "{named:?}");
    assert_eq!(rows.iter().filter(|(_, danger)| *danger).count(), 1, "only Delete is danger: {rows:?}");
}

/// #253: an empty Saved views menu says what a view saves, in one line above Save current view….
#[gpui::test]
fn an_empty_saved_views_menu_says_what_a_view_saves(cx: &mut TestAppContext) {
    use crate::ui::test_support::snapshots;
    let (_r, cx) = rig(cx);
    cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(800.)));
    draw(cx);
    let named = |cx: &mut VisualTestContext, name: &str| {
        cx.update(|window, _| snapshots(window))
            .into_iter()
            .find(|s| s.label() == Some(name) && s.visible())
            .map(|s| s.bounds())
    };
    let at = named(cx, "Saved views").expect("the button is drawn").center();
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_click(at, Modifiers::default());
    draw(cx);
    let line = named(cx, "A view saves the search and the project filter.").expect("EMPTY_VIEWS_UNEXPLAINED");
    let save = named(cx, "Save current view…").expect("the menu is open");
    assert!(line.bottom() <= save.top(), "the line sits above Save current view…");
}
