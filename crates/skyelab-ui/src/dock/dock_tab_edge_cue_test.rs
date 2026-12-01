//! #186 (an escape of #179): at the reporter's strip (the tools panel's default 291 px, "+", Changes, two side chats
//! and Files), the resting state, the active tab flush with an edge, still shows that tabs hide past it: the fade
//! dims the edge tab's title, not only its padding. A tab scrolled out still answers an accessibility press.

use super::dock_tab_fade_test::{select, strip, strip_bounds, tab};
use super::{DockPlacement, PanelId, panel_handle};
use crate::test_support::snapshots;
use gpui::{Bounds, Pixels, TestAppContext, VisualTestContext, px};

const REPORTER: [&str; 5] = ["+", "Changes", "Side chat", "Side chat 2", "Files"];
const WIDTH: Pixels = px(291.);
/// How much of the edge tab's title a fade must dim to be seen (T3's fade is 24 px of content).
const DIMS: Pixels = px(16.);

fn bounds(vcx: &mut VisualTestContext, selector: String) -> Option<Bounds<Pixels>> {
    vcx.debug_bounds(Box::leak(selector.into_boxed_str()))
}

/// The first title (from the `side` edge) whose box shows inside the strip, and how far the fade's cover of its shown
/// part is from [`DIMS`] (or all of a narrower shown part): negative when the fade dims too little.
fn dimmed(vcx: &mut VisualTestContext, count: usize, side: &str) -> (String, Pixels) {
    let strip = strip_bounds(vcx);
    let fade = bounds(vcx, format!("dock-tabs-fade-{side}-Right"))
        .unwrap_or_else(|| panic!("NO_FADE: tabs hide past the {side} edge but it has no fade"));
    let mut titles: Vec<(usize, Bounds<Pixels>)> = (0..count)
        .filter_map(|ix| Some((ix, bounds(vcx, format!("dock-tab-title-{ix}"))?)))
        .filter(|(_, b)| b.right() > strip.left() && b.left() < strip.right())
        .collect();
    if side == "right" {
        titles.reverse();
    }
    let (ix, title) = titles.first().copied().expect("a title shows in the strip");
    // Only the part of the title inside the strip shows; a fade over all of it dims all there is.
    let (left, right) = (
        title.left().max(strip.left()),
        title.right().min(strip.right()),
    );
    let over = fade.right().min(right) - fade.left().max(left);
    let need = DIMS.min(right - left);
    (
        format!("tab {ix} {title:?}, fade {fade:?}, needs {need:?}"),
        over.max(px(0.)) - need,
    )
}

#[gpui::test]
fn the_resting_strip_dims_the_edge_tab_title(cx: &mut TestAppContext) {
    let (area, ids, vcx) = strip(cx, &REPORTER, WIDTH);
    select(&area, ids[4], vcx);
    let (at, over) = dimmed(vcx, ids.len(), "left");
    assert!(
        over >= px(0.),
        "FADE_ON_PADDING: the left fade dims {over:?} of the edge title ({at})"
    );

    // The reporter's step 2: pick "+", then open a new tab (Search) from it.
    select(&area, ids[0], vcx);
    let search = tab("Search", vcx);
    let search_id = PanelId::from(search.entity_id());
    area.update_in(vcx, |area, window, cx| {
        area.add_panel_view(panel_handle(search), DockPlacement::Right, None, window, cx);
        area.select_panel(search_id, window, cx);
    });
    select(&area, search_id, vcx);
    let count = ids.len() + 1;
    let strip = strip_bounds(vcx);
    let shown = bounds(vcx, format!("dock-tab-{}", count - 1)).expect("the Search tab");
    assert!(
        shown.left() >= strip.left() - px(0.5) && shown.right() <= strip.right() + px(0.5),
        "ACTIVE_HIDDEN: the new Search tab is {shown:?} in the strip {strip:?}"
    );
    let (at, over) = dimmed(vcx, count, "left");
    assert!(
        over >= px(0.),
        "FADE_ON_PADDING: after Search opened the left fade dims {over:?} ({at})"
    );

    // Back to "+": the tabs past the right edge get a cue too.
    select(&area, ids[0], vcx);
    let (at, over) = dimmed(vcx, count, "right");
    assert!(
        over >= px(0.),
        "FADE_ON_PADDING: the right fade dims {over:?} of the edge title ({at})"
    );
}

#[gpui::test]
fn a_scrolled_out_tab_answers_an_accessibility_press(cx: &mut TestAppContext) {
    let (area, ids, vcx) = strip(cx, &REPORTER, WIDTH);
    select(&area, ids[4], vcx);
    let strip = strip_bounds(vcx);
    let plus = bounds(vcx, "dock-tab-0".into()).expect("the + tab");
    assert!(
        plus.right() <= strip.left() + px(0.5),
        "precondition: + is scrolled out: {plus:?}"
    );
    assert!(
        vcx.update(|window, _| snapshots(window))
            .iter()
            .any(|s| s.label() == Some("+") && s.role() == Some(gpui::Role::Tab)),
        "+ stays in the tree"
    );
    // The keys onto + (Tab enters on the shown tab, Home goes to the first), then an AXPress on it. GPUI's own
    // fallback clicks the node's centre, outside the strip here; the test window has no a11y, so `A11yPress` runs
    // the tab's a11y Click closure.
    crate::tab_list_test::tab(vcx, true);
    vcx.simulate_keystrokes("home");
    vcx.run_until_parked();
    vcx.dispatch_action(crate::button::A11yPress);
    vcx.run_until_parked();
    let active = area.read_with(vcx, |a, _| {
        a.tabs(DockPlacement::Right).map(|g| g.active_ix)
    });
    assert_eq!(
        active,
        Some(0),
        "PRESS_LOST: AXPress on the scrolled-out + tab didn't pick it"
    );
}
