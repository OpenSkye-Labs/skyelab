//! A long project name at the 360 px thread page keeps the dock toggles on the page: the breadcrumb's floor leaves
//! them room.

use super::script_form_fit::by_id;
use super::thread_worktree::OpenChanges;
use super::*;
use crate::ui::dock::DockPlacement;
use gpui::{px, size};

#[gpui::test]
fn a_long_project_name_keeps_the_toggles_on_the_page(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    cx.simulate_resize(size(px(1200.), px(800.)));
    cx.dispatch_action(OpenChanges);
    cx.run_until_parked();
    ws.update_in(cx, |ws, window, cx| {
        let left = ws.dock_width(DockPlacement::Left, cx);
        let w = px(1200.) - crate::ui::RAIL_W - left - super::dock_fit::MIN_CENTER;
        ws.dock
            .update(cx, |d, cx| d.set_dock_size(DockPlacement::Right, w, window, cx));
    });
    thread.update(cx, |t, cx| {
        t.project_name = "a-really-long-project-folder-name-that-caps".into();
        cx.notify();
    });
    cx.run_until_parked();
    let center_right =
        ws.read_with(cx, |ws, cx| px(1200.) - ws.dock_width(DockPlacement::Right, cx));
    let toggle = by_id(cx, "toggle-right").expect("right toggle");
    assert!(
        toggle.right() <= center_right + px(0.5),
        "TOGGLES_PUSHED_OUT: {toggle:?} past the page's right edge {center_right:?}"
    );
}
