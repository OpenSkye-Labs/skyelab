//! #190: moving the focus along a dock tab strip with the arrow keys (before any Enter) scrolls the focused tab fully
//! into the strip, so its focus ring shows; the shown tab doesn't change.

use super::dock_tab_fade_test::{FIVE, select, strip, strip_bounds};
use gpui::{TestAppContext, VisualTestContext, px};

/// One key down and up, as `dock_tabs_parity_test` sends them.
fn press(vcx: &mut VisualTestContext, key: &str) {
    let stroke = vcx.update(|_, cx| {
        gpui::Keystroke::parse_with_os(key, cx.platform_info().os).expect("a key parses")
    });
    vcx.simulate_event(gpui::KeyDownEvent {
        keystroke: stroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    vcx.simulate_event(gpui::KeyUpEvent { keystroke: stroke });
    vcx.run_until_parked();
}

fn inside(vcx: &mut VisualTestContext, tab: &'static str) -> bool {
    let strip = strip_bounds(vcx);
    let b = vcx.debug_bounds(tab).expect("the tab is drawn");
    b.left() >= strip.left() - px(0.5) && b.right() <= strip.right() + px(0.5)
}

#[gpui::test]
fn an_arrow_onto_a_tab_outside_the_strip_scrolls_it_in(cx: &mut TestAppContext) {
    let (area, ids, vcx) = strip(cx, &FIVE, px(220.));
    select(&area, ids[0], vcx);
    crate::tab_list_test::tab(vcx, true);
    assert!(
        !inside(vcx, "dock-tab-4"),
        "precondition: the last tab starts out of the strip"
    );

    for _ in 0..4 {
        press(vcx, "right");
    }
    vcx.run_until_parked();
    assert!(
        inside(vcx, "dock-tab-4"),
        "the focused last tab stays outside the strip"
    );
    let active = area.read_with(vcx, |area, _| {
        area.tabs(super::DockPlacement::Right).map(|g| g.active_ix)
    });
    assert_eq!(active, Some(0), "moving the focus picked a tab");

    // Home goes back to the first tab, which the strip scrolled past.
    press(vcx, "home");
    vcx.run_until_parked();
    assert!(
        inside(vcx, "dock-tab-0"),
        "the focused first tab stays outside the strip"
    );
}
