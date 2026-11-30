//! Acceptance (#67): with the tools panel open, a toast never covers it (the Changes panel's scope chips, commit
//! message field and Generate button sit at its top).

use super::thread_worktree::OpenChanges;
use super::*;
use crate::ui::dock::DockPlacement;
use crate::workspace::layout::ToggleRightPanel;
use gpui::{px, size};

#[gpui::test]
fn a_toast_stays_left_of_the_tools_panel(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let _thread = project_thread(&f, &ws, cx);
    cx.simulate_resize(size(px(1600.), px(900.)));
    cx.dispatch_action(OpenChanges);
    cx.run_until_parked();
    if !ws.read_with(cx, |ws, cx| {
        ws.dock.read(cx).is_dock_open(DockPlacement::Right)
    }) {
        cx.dispatch_action(ToggleRightPanel);
        cx.run_until_parked();
    }
    let right = ws.read_with(cx, |ws, cx| ws.dock_width(DockPlacement::Right, cx));
    assert!(right > px(0.), "precondition: the tools panel is open");

    cx.update(|window, cx| {
        crate::ui::toast::push(
            window,
            crate::ui::toast::Toast::new("Removed binding for api").action("Undo", |_, _| {}),
            cx,
        )
    });
    cx.run_until_parked();
    let toast = cx.debug_bounds("toast-1").expect("the toast is drawn");
    let panel_left = px(1600.) - right;
    assert!(
        toast.right() <= panel_left,
        "OVER_PANEL: toast {toast:?} reaches past the tools panel's left edge {panel_left:?}"
    );
}
