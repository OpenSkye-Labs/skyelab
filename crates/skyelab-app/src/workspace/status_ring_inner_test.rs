//! #248.5: once Tab moves into the status bar, its control wears the ring and the bar's own F6 ring goes.

use gpui::TestAppContext;

#[gpui::test]
fn the_bar_ring_goes_when_a_control_inside_has_focus(cx: &mut TestAppContext) {
    let (r, cx) = super::focus_rig::rig_with_threads(1, cx);
    let _view = super::focus_rig::four_turns(&r, cx);
    let on_bar = |cx: &mut gpui::VisualTestContext| {
        cx.update(|window, _| crate::ui::test_support::focused_node(window))
            .is_some_and(|n| n.label() == Some("Status bar"))
    };
    for _ in 0..8 {
        if on_bar(cx) {
            break;
        }
        cx.simulate_keystrokes("f6");
        cx.run_until_parked();
    }
    assert!(on_bar(cx), "F6 never reached the status bar");
    assert!(cx.debug_bounds("status-ring").is_some(), "the bar wears its F6 ring");
    super::focus_rig::press(cx, "tab");
    let stop = super::focus_rig::stop(cx).expect("a stop inside the bar");
    assert!(stop.name.starts_with("Folder: "), "Tab went to {:?}", stop.name);
    assert!(
        cx.debug_bounds("status-ring").is_none(),
        "DOUBLE_RING: the bar keeps its ring while {:?} inside it has focus",
        stop.name
    );
}
