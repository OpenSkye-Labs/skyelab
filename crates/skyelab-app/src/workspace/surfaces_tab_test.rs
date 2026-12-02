//! #206: in the empty "Open a surface" tools sheet, every Tab stop is a named kit control (the surface rows are
//! buttons) and Tab stays in the sheet.

use super::focus_rig::{named, rig_with_threads};
use super::layout::ToggleRightPanel;
use crate::ui::dock::DockPlacement;
use gpui::{TestAppContext, px, size};

#[gpui::test]
fn tab_in_the_empty_sheet_lands_only_on_named_surface_controls(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(1, cx);
    cx.simulate_resize(size(px(900.), px(800.)));
    cx.run_until_parked();
    if !r.ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_dock_open(DockPlacement::Right)) {
        cx.dispatch_action(ToggleRightPanel);
        cx.run_until_parked();
    }
    // Walk the sheet at rest: mid-slide its header's menu button (a stop since #227) is past the window's edge.
    cx.executor().advance_clock(crate::ui::motion::SHEET * 2);
    cx.run_until_parked();
    let mut names = Vec::new();
    for _ in 0..12 {
        cx.simulate_keystrokes("tab");
        names.push(named(cx));
    }
    assert!(names.iter().any(|n| n.contains("Terminal")), "no surface row was a stop: {names:?}");
    let sheet = cx.debug_bounds("dock-overlay").expect("the sheet is drawn");
    for _ in 0..12 {
        cx.simulate_keystrokes("tab");
        let at = super::focus_rig::stop(cx).expect("a stop").bounds;
        assert!(sheet.contains(&at.center()), "Tab left the sheet: {names:?}");
    }
}
