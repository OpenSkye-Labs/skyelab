//! Acceptance (#253): the sidebar's last visible row, cut by the list's edge above the footer, fades out there instead
//! of stopping mid-line; at the list's end, or with every row in view, nothing fades.

use super::manage_harness::rig;
use gpui::{TestAppContext, VisualTestContext, px, size};

const FADE: &str = "list-bottom-fade";

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        window.draw(cx).clear(cx);
    });
}

#[gpui::test]
fn a_cut_last_row_fades_above_the_footer(cx: &mut TestAppContext) {
    let (r, cx) = rig(cx);
    cx.simulate_resize(size(px(1200.), px(500.)));
    draw(cx);
    assert!(cx.debug_bounds(FADE).is_none(), "every row in view: no fade");
    for i in 0..40 {
        r.thread(&format!("Thread {i}"), cx);
    }
    draw(cx);
    let fade = cx.debug_bounds(FADE).expect("LAST_ROW_CUT_WITHOUT_FADE: rows sit below the list's edge");
    let refresh = cx.debug_bounds("sidebar-update-check").expect("the footer is drawn");
    assert!(fade.bottom() <= refresh.top(), "the fade ends above the footer: {fade:?} vs {refresh:?}");

    let list = r.ws.read_with(cx, |ws, cx| ws.sidebar.read(cx).list.clone());
    // The wheel, as a user scrolls: down until the end is in view.
    let at = list.viewport_bounds().center();
    for _ in 0..40 {
        cx.simulate_event(gpui::ScrollEvent {
            position: at,
            delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(-200.))),
            ..Default::default()
        });
        draw(cx);
    }
    assert!(cx.debug_bounds(FADE).is_none(), "at the list's end: no fade");
}
