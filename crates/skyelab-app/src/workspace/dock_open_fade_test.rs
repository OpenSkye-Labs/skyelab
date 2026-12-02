//! Acceptance (#238.7): a docked panel fades in as it opens (`motion::FADE_FAST`), asking for frames while it does,
//! and opens at once with Reduce Motion on. Its close keeps the spring collapse (`dock_motion_test`).

use super::manage_harness::{Rig, rig};
use crate::ui::dock::DockPlacement;
use gpui::{TestAppContext, VisualTestContext};
use std::time::Duration;

fn pending_frames(cx: &mut VisualTestContext) -> usize {
    let n = cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    n
}

fn settle(cx: &mut VisualTestContext) {
    for _ in 0..80 {
        cx.executor().advance_clock(Duration::from_millis(16));
        if pending_frames(cx) == 0 {
            return;
        }
    }
    panic!("the window never settled");
}

fn toggle_sidebar(r: &Rig, cx: &mut VisualTestContext) {
    r.ws.update_in(cx, |ws, window, cx| ws.toggle_sidebar(&super::ToggleSidebar, window, cx));
    cx.run_until_parked();
}

fn opening(cx: &mut VisualTestContext) -> bool {
    let sel: &'static str = format!("dock-opening-{}", DockPlacement::Left as u8).leak();
    cx.debug_bounds(sel).is_some()
}

#[gpui::test]
fn an_opening_dock_fades_in(cx: &mut TestAppContext) {
    let (r, cx) = rig(cx);
    cx.update(|_, cx| cx.set_reduce_motion(false));
    settle(cx);
    toggle_sidebar(&r, cx);
    settle(cx);
    toggle_sidebar(&r, cx);
    assert!(opening(cx), "NO_FADE: the sidebar opened in one frame");
    assert!(pending_frames(cx) > 0, "the fade asks for frames");
    settle(cx);
}

#[gpui::test]
fn reduce_motion_opens_the_dock_at_once(cx: &mut TestAppContext) {
    let (r, cx) = rig(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    settle(cx);
    toggle_sidebar(&r, cx);
    settle(cx);
    toggle_sidebar(&r, cx);
    assert!(!opening(cx), "no fade with Reduce Motion");
    assert_eq!(pending_frames(cx), 0, "an instant open asks for no frames");
}
