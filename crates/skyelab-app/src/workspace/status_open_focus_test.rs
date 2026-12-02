//! Acceptance (#235): opening Devices from the status bar puts the keys on a named stop inside the Devices panel,
//! never on the window.

use gpui::TestAppContext;

#[gpui::test]
fn devices_from_the_status_bar_focuses_a_named_stop_inside_it(cx: &mut TestAppContext) {
    let (r, cx) = super::focus_rig::rig_with_threads(1, cx);
    super::focus_rig::press_until(cx, "tab", |n| n == "Devices");
    super::focus_rig::press(cx, "enter");
    let inside = r.ws.update_in(cx, |ws, window, cx| {
        let panel = ws.devices.as_ref().and_then(|p| p.upgrade()).expect("Devices opened");
        gpui::Focusable::focus_handle(panel.read(cx), cx).contains_focused(window, cx)
    });
    assert!(inside, "the keys stayed outside the Devices panel");
    if let Some(p) = super::focus_rig::stop_problem(cx) {
        panic!("UNNAMED: after opening Devices, {p}");
    }
    assert_eq!(super::focus_rig::named(cx), "Devices", "the keys landed on the panel's named group");
}
