//! #251 item 3: builds from 2026-11-26 to 2026-12-01 saved the width the fit squeezed the tools panel to on a narrow
//! window as the user's width, so a reporter's 1942 pt window kept reopening it at 293 pt, where diffs and files are
//! unreadable. A restored width under the readable floor comes back at the default; a wider one is kept.

use super::threads_test::{fixture, open_workspace, setup};
use crate::ui::dock::DockPlacement;
use gpui::{TestAppContext, px, size};

fn restored(width: i32, cx: &mut TestAppContext) -> gpui::Pixels {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    cx.simulate_resize(size(px(1940.), px(1290.)));
    cx.run_until_parked();
    let saved = skyelab_core::WindowLayout {
        right_panel_open: true,
        right_panel_width: width,
        ..Default::default()
    };
    ws.update_in(cx, |ws, window, cx| ws.restore_layout(None, Some(&saved), window, cx));
    cx.run_until_parked();
    ws.read_with(cx, |ws, cx| ws.dock.read(cx).dock_size(DockPlacement::Right).unwrap_or_default())
}

#[gpui::test]
fn a_squeezed_saved_width_restores_at_the_default(cx: &mut TestAppContext) {
    assert_eq!(restored(293, cx), px(560.), "the reporter's saved 293 pt");
}

#[gpui::test]
fn a_readable_saved_width_is_kept(cx: &mut TestAppContext) {
    assert_eq!(restored(480, cx), px(480.));
}
