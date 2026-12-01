//! #179: whatever makes a tab active in an overflowing strip (a pick, a new tab), the strip scrolls it fully into view.

use super::dock_tab_fade_test::{FIVE, select, strip, strip_bounds, tab};
use super::{DockPlacement, panel_handle};
use gpui::{TestAppContext, VisualTestContext, px};

fn assert_whole(vcx: &mut VisualTestContext, ix: usize, when: &str) {
    let strip = strip_bounds(vcx);
    let tab = vcx
        .debug_bounds(Box::leak(format!("dock-tab-{ix}").into_boxed_str()))
        .unwrap_or_else(|| panic!("precondition: tab {ix} is laid out"));
    assert!(
        tab.left() >= strip.left() - px(0.5) && tab.right() <= strip.right() + px(0.5),
        "ACTIVE_HIDDEN: {when}, the active tab {tab:?} leaves the strip {strip:?}"
    );
}

#[gpui::test]
fn the_active_tab_is_scrolled_fully_into_view(cx: &mut TestAppContext) {
    let (area, ids, vcx) = strip(cx, &FIVE, px(220.));
    for (ix, when) in [
        (4, "last picked"),
        (0, "first picked"),
        (3, "fourth picked"),
    ] {
        select(&area, ids[ix], vcx);
        assert_whole(vcx, ix, when);
    }
    select(&area, ids[0], vcx);
    let new = tab("Foxtrot six", vcx);
    area.update_in(vcx, |area, window, cx| {
        area.add_panel_view(panel_handle(new), DockPlacement::Right, None, window, cx)
    });
    for _ in 0..2 {
        vcx.update(|window, _| window.refresh());
        vcx.run_until_parked();
    }
    assert_whole(vcx, 5, "a new tab opened");
}

#[gpui::test]
fn a_clicked_tab_half_past_the_edge_is_scrolled_fully_into_view(cx: &mut TestAppContext) {
    // Wide enough that the third tab (at its floor since #188) shows more than a sliver before the edge.
    let (area, ids, vcx) = strip(cx, &FIVE, px(260.));
    select(&area, ids[0], vcx);
    let strip = strip_bounds(vcx);
    let half = (0..FIVE.len())
        .filter_map(|ix| {
            let b = vcx.debug_bounds(Box::leak(format!("dock-tab-{ix}").into_boxed_str()))?;
            (b.left() < strip.right() - px(4.) && b.right() > strip.right() + px(0.5))
                .then_some((ix, b))
        })
        .next();
    let (ix, b) = half.expect("precondition: a tab sits half past the strip's right edge");
    let visible = gpui::point((b.left() + strip.right()) / 2., b.center().y);
    vcx.simulate_click(visible, gpui::Modifiers::none());
    for _ in 0..2 {
        vcx.update(|window, _| window.refresh());
        vcx.run_until_parked();
    }
    assert_whole(vcx, ix, "a half-hidden tab clicked");
}
