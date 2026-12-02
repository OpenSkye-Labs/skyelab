//! A dock closed since the window opened fades in on its first open, like one closed later.
use super::manage_harness::rig;
use crate::ui::dock::DockPlacement;
use gpui::TestAppContext;

#[gpui::test]
fn a_dock_closed_since_startup_fades_on_its_first_open(cx: &mut TestAppContext) {
    let (r, cx) = rig(cx);
    cx.update(|_, cx| cx.set_reduce_motion(false));
    cx.run_until_parked();
    // The window has drawn past its first frame, as any window has by the time a user opens a dock.
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    let open = r.ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_dock_open(DockPlacement::Right));
    assert!(!open, "precondition: the right dock starts closed");
    r.ws.update_in(cx, |ws, window, cx| ws.toggle(DockPlacement::Right, window, cx));
    cx.run_until_parked();
    assert!(
        r.ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_dock_open(DockPlacement::Right)),
        "precondition: the right dock opened"
    );
    let sel: &'static str = format!("dock-opening-{}", DockPlacement::Right as u8).leak();
    assert!(cx.debug_bounds(sel).is_some(), "NO_FADE: the right dock's first open did not fade");
}
