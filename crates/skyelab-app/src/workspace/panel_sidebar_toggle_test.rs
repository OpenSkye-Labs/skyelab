//! Review (#173): opening the sidebar beside an inline tools panel never floats the panel over it; like T3, the
//! window width alone decides when the panel becomes a sheet.

use super::layout::ToggleRightPanel;
use super::threads_test::{fixture, open_workspace, setup};
use crate::ui::dock::DockPlacement;
use gpui::{TestAppContext, px, size};

#[gpui::test]
fn opening_the_sidebar_beside_an_inline_panel_leaves_the_sidebar_usable(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    cx.simulate_resize(size(px(1100.), px(800.)));
    cx.run_until_parked();
    ws.update_in(cx, |ws, window, cx| {
        if ws.dock.read(cx).is_dock_open(DockPlacement::Left) {
            ws.toggle(DockPlacement::Left, window, cx);
        }
    });
    if !ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_dock_open(DockPlacement::Right)) {
        cx.dispatch_action(ToggleRightPanel);
    }
    cx.run_until_parked();
    let inline = ws.read_with(cx, |ws, cx| {
        let d = ws.dock.read(cx);
        d.is_dock_open(DockPlacement::Right) && !d.is_overlay()
    });
    assert!(inline, "precondition: at 1100 with no sidebar the panel sits beside the thread");
    ws.update_in(cx, |ws, window, cx| ws.toggle(DockPlacement::Left, window, cx));
    cx.run_until_parked();
    let (left_open, covered) = ws.read_with(cx, |ws, cx| {
        let d = ws.dock.read(cx);
        (d.is_dock_open(DockPlacement::Left), d.is_overlay())
    });
    assert!(left_open, "the sidebar opened");
    assert!(!covered, "SIDEBAR_UNDER_MODAL");
}
