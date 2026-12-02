//! The status bar stays clickable beside a floating tools sheet: whatever its items open there must take the keys
//! itself, or the modal key guard would pull every key back into the sheet.

use super::{OpenDevices, ToggleBottomPanel};
use super::focus_rig::{four_turns, resize, rig_with_threads, settle_sheet};
use super::layout::ToggleRightPanel;
use crate::remote::OpenRemote;
use crate::ui::test_support::focused_node;
use gpui::{Action, TestAppContext};

#[gpui::test]
fn status_bar_items_opened_beside_the_sheet_keep_their_keys(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(1, cx);
    let view = four_turns(&r, cx);
    let mut found = Vec::new();
    let items: [(&str, Box<dyn Action>); 3] = [
        ("Terminal", Box::new(ToggleBottomPanel)),
        ("Devices", Box::new(OpenDevices)),
        ("Sharing", Box::new(OpenRemote)),
    ];
    for (item, action) in items {
        resize(&r, 900., 800., cx);
        if !r.ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_overlay()) {
            cx.dispatch_action(ToggleRightPanel);
            cx.run_until_parked();
        }
        settle_sheet(cx);
        assert!(r.ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_overlay()), "precondition: {item}: the sheet floats");
        view.update_in(cx, |v, window, cx| v.prompt.update(cx, |p, cx| p.set_value("", window, cx)));
        cx.update(|window, cx| window.dispatch_action(action, cx));
        cx.run_until_parked();
        settle_sheet(cx);
        let at = cx.update(|window, _| focused_node(window)).map(|n| format!("{:?} {:?}", n.role(), n.label()));
        if cx.update(|window, cx| crate::ui::modal_guard::modal_outside(window, cx).is_some()) {
            found.push(format!("{item}: opened with the focus outside every open modal, on {at:?}"));
        }
        cx.simulate_keystrokes("x");
        cx.run_until_parked();
        if view.read_with(cx, |v, cx| !v.prompt.read(cx).value().is_empty()) {
            found.push(format!("{item}: a key reached the prompt under the sheet"));
        }
        cx.simulate_keystrokes("escape escape");
        cx.run_until_parked();
        if r.ws.read_with(cx, |ws, _| ws.settings_open) {
            r.ws.update_in(cx, |ws, window, cx| ws.close_settings(window, cx));
            cx.run_until_parked();
        }
    }
    assert!(found.is_empty(), "status bar beside the sheet:\n{}", found.join("\n"));
}
