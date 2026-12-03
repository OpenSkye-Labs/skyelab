//! #251 item 5: the "Open a surface" tab's letter keys (B, T, F, …) didn't say they only work while that tab has
//! focus, and its disabled rows (Pull request, Linked items) said why only in a hover tooltip. The tab says when its
//! letters work, and each disabled row shows its reason as text under its name.

use super::focus_rig::rig_with_threads;
use super::layout::ToggleRightPanel;
use crate::ui::dock::DockPlacement;
use crate::ui::shown_text;
use gpui::{TestAppContext, px, size};

#[gpui::test]
fn the_tab_says_when_letters_work_and_why_rows_are_off(cx: &mut TestAppContext) {
    let (r, cx) = rig_with_threads(1, cx);
    cx.simulate_resize(size(px(1940.), px(1290.)));
    cx.run_until_parked();
    shown_text::clear();
    if !r.ws.read_with(cx, |ws, cx| ws.dock.read(cx).is_dock_open(DockPlacement::Right)) {
        cx.dispatch_action(ToggleRightPanel);
    }
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let text = |key: &str| shown_text::shown(key).into_iter().next().map(|(t, _)| t);
    let hint = text("surfaces-keys").expect("NO_HINT: the tab doesn't say when its letters work");
    assert!(hint.contains("while this tab has focus"), "{hint:?}");
    assert_eq!(
        text("surface-why:Linked items").as_deref(),
        Some("No linked items available."),
        "NO_REASON: a disabled row shows why as text"
    );
}
