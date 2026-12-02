//! Acceptance (#238.2): F6 stops on the status bar (its named "Status bar" toolbar), and Tab reaches the bar's
//! controls last, after the docks and the page: before, Tab put them between the rail's Settings and the sidebar.

use gpui::TestAppContext;

#[gpui::test]
fn f6_stops_on_the_status_bar(cx: &mut TestAppContext) {
    let (_r, cx) = super::focus_rig::rig_with_threads(1, cx);
    let _view = super::focus_rig::four_turns(&_r, cx);
    let mut seen = Vec::new();
    for _ in 0..8 {
        cx.simulate_keystrokes("f6");
        cx.run_until_parked();
        let node = cx.update(|window, _| crate::ui::test_support::focused_node(window));
        let at = node.map(|n| (n.role(), n.label().unwrap_or_default().to_owned()));
        if at.as_ref().is_some_and(|(role, name)| *role == Some(gpui::accesskit::Role::Toolbar) && name == "Status bar") {
            assert!(cx.debug_bounds("status-ring").is_some(), "NO_RING: F6 landed on the bar with no ring drawn");
            return;
        }
        seen.push(at);
    }
    panic!("F6 never stopped on the status bar: {seen:?}");
}

#[gpui::test]
fn tab_reaches_the_status_bar_last(cx: &mut TestAppContext) {
    let (r, cx) = super::focus_rig::rig_with_threads(1, cx);
    let shown = r.ws.read_with(cx, |ws, _| ws.folder.clone());
    let folder = format!("Folder: {}", crate::ui::short_path(&shown, dirs::home_dir().as_deref()));
    super::focus_rig::press_until(cx, "tab", |n| n == folder);
    super::focus_rig::press(cx, "shift-tab");
    let before = super::focus_rig::stop(cx).expect("a stop before the bar");
    assert!(
        before.bounds.left() >= crate::ui::RAIL_W,
        "TAB_ORDER: the stop before the status bar is {:?} in the rail; the bar must come after the page and docks",
        before.name
    );
    super::focus_rig::press_until(cx, "tab", |n| n == "Devices");
    super::focus_rig::press(cx, "tab");
    let after = super::focus_rig::stop(cx).expect("a stop after the bar");
    assert!(
        after.bounds.left() < crate::ui::RAIL_W,
        "TAB_ORDER: Tab after the bar's last item went to {:?}, not back to the window's first stop (the rail)",
        after.name
    );
}
