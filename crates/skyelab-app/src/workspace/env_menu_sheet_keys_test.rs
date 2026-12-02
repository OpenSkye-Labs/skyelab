//! The machine menu, drawn over the whole window, keeps its keys while the tools sheet floats: it is a modal of its own.

use super::env_harness::*;
use super::env_picker::ToggleEnvironments;
use super::focus_rig::{four_turns, resize, rig_with_threads, settle_sheet};
use super::layout::ToggleRightPanel;
use gpui::TestAppContext;
use std::sync::Arc;

#[gpui::test]
fn the_machine_menu_over_the_sheet_keeps_its_keys(cx: &mut TestAppContext) {
    let remote = remote_side(FakeTailnet::default());
    let (r, cx) = rig_with_threads(1, cx);
    let _view = four_turns(&r, cx);
    r.ws.update_in(cx, |ws, window, cx| ws.set_environments(Arc::new(FakeTailnet::default()), None, remote.options(), window, cx));
    resize(&r, 900., 800., cx);
    cx.dispatch_action(ToggleRightPanel);
    cx.run_until_parked();
    settle_sheet(cx);
    cx.dispatch_action(ToggleEnvironments);
    cx.run_until_parked();
    let picker = r.ws.read_with(cx, |ws, _| ws.env_picker().expect("picker"));
    assert!(picker.read_with(cx, |p, _| p.open), "precondition: the machine menu opened");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!picker.read_with(cx, |p, _| p.open), "MACHINE_MENU_KEYS_TAKEN: Esc went to the sheet, not the menu");
}
