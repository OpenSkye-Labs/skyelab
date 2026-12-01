//! The right panel opened on a narrow window gives up width so the thread keeps its room.

use super::layout::ToggleRightPanel;
use super::threads_test::{fixture, open_workspace, setup};
use gpui::{TestAppContext, px, size};
use crate::ui::dock::DockPlacement;

#[gpui::test]
fn a_narrow_window_keeps_room_for_the_thread(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    cx.simulate_resize(size(px(760.), px(640.)));
    ws.update_in(cx, |ws, window, cx| {
        ws.dock.update(cx, |dock, cx| {
            dock.set_dock_size(DockPlacement::Right, px(560.), window, cx)
        })
    });
    cx.dispatch_action(ToggleRightPanel);
    cx.run_until_parked();
    let (left, right, floating) = ws.read_with(cx, |ws, cx| {
        (
            ws.dock_width(DockPlacement::Left, cx),
            ws.dock_width(DockPlacement::Right, cx),
            ws.dock.read(cx).is_overlay(),
        )
    });
    assert!(right > px(0.), "the panel opened");
    assert_eq!(left, px(0.), "the sidebar made room");
    let center = px(760.) - crate::ui::RAIL_W - left - right;
    // No room beside it even without the sidebar: it floats over the thread instead of squeezing it (#173).
    assert!(
        floating || center >= super::dock_fit::MIN_CENTER,
        "thread keeps {center:?} beside a {right:?} panel"
    );
}

#[gpui::test]
fn a_window_too_narrow_for_the_panel_floats_it_on_resize(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    cx.dispatch_action(ToggleRightPanel);
    cx.run_until_parked();
    cx.simulate_resize(size(px(640.), px(640.)));
    // What the window-bounds observer does after a resize (it is set up by restore_layout, which tests don't call).
    ws.update_in(cx, |ws, window, cx| ws.fit_right_dock(false, window, cx));
    cx.run_until_parked();
    let (open, floating) = ws.read_with(cx, |ws, cx| {
        let dock = ws.dock.read(cx);
        (dock.is_dock_open(DockPlacement::Right), dock.is_overlay())
    });
    assert!(open && floating, "no room beside the thread: it floats over it, still open (#173)");
}

/// A center squeezed to 240 px (the sidebar dragged wide): the header's title truncates instead of running under the
/// account chip.
#[gpui::test]
fn a_very_narrow_thread_header_never_draws_text_over_text(cx: &mut TestAppContext) {
    let f = super::worktree_thread_test::fixture();
    let (ws, _thread, cx) = super::worktree_thread_test::open_thread(&f, cx);
    cx.simulate_resize(size(px(800.), px(640.)));
    ws.update_in(cx, |ws, window, cx| {
        let left = px(800.) - crate::ui::RAIL_W - px(240.);
        ws.dock.update(cx, |dock, cx| {
            dock.set_dock_size(DockPlacement::Left, left, window, cx)
        })
    });
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let title = cx.debug_bounds("thread-header-title").expect("title drawn");
    let account = cx.debug_bounds("thread-header-account").expect("account drawn");
    assert!(
        title.right() <= account.left(),
        "title {title:?} runs into the account chip {account:?}"
    );
}
