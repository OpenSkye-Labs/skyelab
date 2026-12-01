//! #179: picking a tab from the keyboard (Tab into the strip, arrows to it, then Enter) scrolls it fully into view, as a click does.

use super::dock_tab_fade_test::{FIVE, select, strip, strip_bounds};
use gpui::{TestAppContext, VisualTestContext, px};

/// One key down and up, as `dock_tabs_parity_test` sends them (a keyboard click needs both).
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

#[gpui::test]
fn a_tab_picked_from_the_keyboard_is_scrolled_into_view(cx: &mut TestAppContext) {
    let (area, ids, vcx) = strip(cx, &FIVE, px(220.));
    select(&area, ids[0], vcx);
    // Tab enters the list on its selected tab (the window's only tab stop), as a user's keys do.
    crate::tab_list_test::tab(vcx, true);
    let strip = strip_bounds(vcx);
    let last = vcx.debug_bounds("dock-tab-4").expect("the last tab");
    assert!(
        last.right() > strip.right() + px(0.5),
        "precondition: the last tab starts out of view"
    );

    for key in ["right", "right", "right", "right", "enter"] {
        press(vcx, key);
    }
    for _ in 0..2 {
        vcx.update(|window, _| window.refresh());
        vcx.run_until_parked();
    }
    let active = area.read_with(vcx, |area, _| {
        area.tabs(super::DockPlacement::Right).map(|g| g.active_ix)
    });
    assert_eq!(
        active,
        Some(4),
        "precondition: arrows and Enter picked the last tab"
    );
    let strip = strip_bounds(vcx);
    let last = vcx.debug_bounds("dock-tab-4").expect("the last tab");
    assert!(
        last.left() >= strip.left() - px(0.5) && last.right() <= strip.right() + px(0.5),
        "ACTIVE_HIDDEN: the last tab, picked with the keyboard, is {last:?} in the strip {strip:?}"
    );
}
