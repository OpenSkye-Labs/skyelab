//! #185 (its last point): with Settings open at 1100 px and the tools panel inline, the window narrows to 900 px and
//! Esc closes Settings. The panel floats as a sheet, and the focus must be on a named control inside it.

use super::focus_rig::{named, rig_with_threads, stop};
use super::layout::ToggleRightPanel;
use crate::ui::dock::DockPlacement;
use gpui::{TestAppContext, px, size};

#[gpui::test]
fn esc_closing_settings_over_a_narrowed_window_focuses_the_sheet(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(1, cx);
    cx.simulate_resize(size(px(1100.), px(800.)));
    cx.run_until_parked();
    if !r.ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_dock_open(DockPlacement::Right)) {
        cx.dispatch_action(ToggleRightPanel);
        cx.run_until_parked();
    }
    cx.dispatch_action(crate::workspace::OpenSettings);
    cx.run_until_parked();
    cx.simulate_resize(size(px(900.), px(800.)));
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(
        r.ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_overlay()),
        "precondition: the panel floats as a sheet"
    );
    let name = named(cx);
    let sheet = cx.debug_bounds("dock-overlay").expect("the sheet is drawn");
    let at = stop(cx).expect("a stop").bounds;
    assert!(sheet.contains(&at.center()), "{name:?} is outside the sheet");
}
