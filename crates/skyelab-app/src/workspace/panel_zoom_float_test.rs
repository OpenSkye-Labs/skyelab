//! Review (#173): a panel floated while zoomed still gives the keys back when it closes.

use super::devices_tests::{Fake, open};
use super::*;
use crate::ui::dock::{DockPlacement, ToggleZoom};
use gpui::{px, size};
use std::sync::Arc;

#[gpui::test]
fn a_panel_floated_while_zoomed_gives_the_keys_back(cx: &mut gpui::TestAppContext) {
    let (ws, panel, cx) = open(cx, Arc::<Fake>::default());
    panel.update_in(cx, |p, window, cx| p.focus_handle(cx).focus(window, cx));
    cx.run_until_parked();
    cx.dispatch_action(ToggleZoom);
    cx.run_until_parked();
    assert!(ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_zoomed()), "precondition: zoomed");
    cx.simulate_resize(size(px(700.), px(640.)));
    ws.update_in(cx, |ws, window, cx| ws.fit_right_dock(false, window, cx));
    cx.run_until_parked();
    for _ in 0..2 {
        ws.update_in(cx, |ws, window, cx| ws.hide_right(&super::layout::HideRightPanel, window, cx));
        cx.run_until_parked();
    }
    let (open, in_panel) = ws.update_in(cx, |ws, window, cx| {
        (ws.dock.read(cx).is_dock_open(DockPlacement::Right), panel.focus_handle(cx).is_focused(window))
    });
    assert!(!open, "precondition: closed");
    assert!(!in_panel, "FOCUS_LEFT_IN_CLOSED_PANEL");
}
