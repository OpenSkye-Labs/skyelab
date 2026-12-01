//! Review (#173): a drag after fitting is the width saved, not the width the user had before the fit.

use super::layout::ToggleRightPanel;
use super::threads_test::{fixture, open_workspace, setup};
use crate::ui::dock::DockPlacement;
use gpui::{px, size};
use std::time::Duration;

#[gpui::test]
fn a_drag_after_fitting_is_the_width_saved(cx: &mut gpui::TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let path = f.project_dir.parent().expect("root").join("settings.toml");
    let (ws, cx) = open_workspace(&f, cx);
    cx.simulate_resize(size(px(1940.), px(1290.)));
    cx.run_until_parked();
    ws.update_in(cx, |ws, window, cx| ws.restore_layout(Some(path.clone()), None, window, cx));
    if !ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_dock_open(DockPlacement::Right)) {
        cx.dispatch_action(ToggleRightPanel);
    }
    cx.run_until_parked();
    cx.simulate_resize(size(px(1300.), px(1000.)));
    cx.run_until_parked();
    ws.update_in(cx, |ws, window, cx| {
        ws.dock.update(cx, |d, cx| d.set_dock_size(DockPlacement::Right, px(300.), window, cx))
    });
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
    let saved = skyelab_core::AppSettings::load(&path).expect("load");
    let w = saved.saved_windows().first().expect("one window").right_panel_width;
    assert_eq!(w, 300, "SAVED_STALE_WANT");
}
