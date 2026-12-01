//! #201.1: narrowing a dock keeps its active tab in view. Picking a tab scrolls it in (#179); a resize must too, or the
//! last tab, active and flush with the edge before, ends up cut under the right fade with nothing past it.

use super::DockPlacement;
use super::dock_tab_fade_test::{FIVE, select, strip, strip_bounds};
use gpui::{TestAppContext, px};

#[gpui::test]
fn narrowing_the_dock_keeps_the_active_tab_in_view(cx: &mut TestAppContext) {
    let (area, ids, vcx) = strip(cx, &FIVE, px(900.));
    let last = FIVE.len() - 1;
    select(&area, ids[last], vcx);
    for width in [px(600.), px(420.), px(291.)] {
        area.update_in(vcx, |area, window, cx| {
            area.set_dock_size(DockPlacement::Right, width, window, cx)
        });
        for _ in 0..3 {
            vcx.update(|window, _| window.refresh());
            vcx.run_until_parked();
        }
        let strip = strip_bounds(vcx);
        let tab = vcx
            .debug_bounds(Box::leak(format!("dock-tab-{last}").into_boxed_str()))
            .expect("the active tab");
        assert!(
            tab.right() <= strip.right() + px(0.5) && tab.left() >= strip.left() - px(0.5),
            "CUT_AFTER_RESIZE: at a {width:?} dock the active tab {tab:?} isn't inside the strip {strip:?}"
        );
    }
}

/// #201.3: the strip is a named `tablist`, not an empty one.
#[gpui::test]
fn the_tab_strip_is_a_named_list(cx: &mut TestAppContext) {
    let (_area, _ids, vcx) = strip(cx, &FIVE, px(291.));
    let names: Vec<String> = vcx.update(|window, _| {
        crate::test_support::snapshots(window)
            .iter()
            .filter(|s| s.role() == Some(gpui::accesskit::Role::TabList))
            .map(|s| s.label().unwrap_or_default().to_owned())
            .collect()
    });
    assert!(
        names.contains(&"Right panel tabs".to_owned()),
        "BARE_NAME: the tab lists are named {names:?}"
    );
}
