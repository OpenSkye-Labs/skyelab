//! #260 item 4: Maximize Panel is a toolbar button on every tab that can zoom, not only on the one panel that asked
//! for it ("Open a surface"); elsewhere it hid in the "…" menu.

use super::dock_tab_fade_test::strip;
use gpui::{TestAppContext, px};

#[gpui::test]
fn a_plain_panels_tab_bar_shows_maximize(cx: &mut TestAppContext) {
    let (_, _, vcx) = strip(cx, &["Alpha one", "Bravo two"], px(600.));
    assert!(
        vcx.debug_bounds("dock-tab-bar-zoom-control").is_some(),
        "NO_MAXIMIZE: a plain panel's tab bar draws no Maximize button"
    );
}
