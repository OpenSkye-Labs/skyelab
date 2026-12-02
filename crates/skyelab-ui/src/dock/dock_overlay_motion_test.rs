//! #180: the sheet slides in from the right and fades in over `motion::SHEET` while its backdrop dims the page to
//! 60% of the background (T3's right-panel sheet); Reduce Motion shows it at rest at once. The close's motion needs
//! a renderer that animates closes, so the app's `dock_sheet_close_test` covers it.

use super::dock_engine_test::{RIGHT, rig};
use crate::motion::{SHEET, SHEET_SLIDE};
use crate::test_support::snapshots;
use gpui::VisualTestContext;
use gpui::accesskit::Role;
use std::time::Duration;

/// The backdrop's dim: the alpha of the full-width quad painted in the background's color.
fn dim(cx: &mut VisualTestContext) -> f32 {
    cx.update(|window, cx| {
        let bg = crate::ActiveTheme::theme(cx).background;
        let wide = f32::from(window.viewport_size().width) * window.scale_factor() * 0.9;
        window
            .painted_quads()
            .iter()
            .filter_map(|q| q.background.as_solid().map(|c| (q.bounds, c)))
            .filter(|(b, c)| {
                b.size.width.0 >= wide && (c.h, c.s, c.l) == (bg.h, bg.s, bg.l) && c.a < 0.99
            })
            .map(|(_, c)| c.a)
            .fold(0., f32::max)
    })
}

/// How far the sheet sits left of where it rests, against the right edge.
fn offset(cx: &mut VisualTestContext) -> f32 {
    let sheet = cx.debug_bounds("dock-overlay").expect("the sheet is drawn");
    let center = cx
        .debug_bounds("content-Center")
        .expect("the page is drawn");
    f32::from(center.right() - sheet.right())
}

fn frame(cx: &mut VisualTestContext, ms: u64) {
    cx.executor().advance_clock(Duration::from_millis(ms));
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
}

#[gpui::test]
fn the_sheet_slides_and_fades_in_over_a_dimming_backdrop(cx: &mut gpui::TestAppContext) {
    let mut r = rig(cx);
    r.vcx.update(|_, cx| cx.set_reduce_motion(false));
    let tool = r.fix("Tool", false, true);
    r.dock(RIGHT, &[&tool], 400.);
    r.act(|a, _, cx| a.set_overlay(Some("Close tools panel".into()), cx));

    let (start_dim, start_off) = (dim(r.vcx), offset(r.vcx));
    assert!(start_dim < 0.05, "the backdrop starts clear: {start_dim}");
    assert!(
        (start_off + SHEET_SLIDE).abs() < 1.,
        "the sheet starts {SHEET_SLIDE} px out: {start_off}"
    );

    frame(r.vcx, SHEET.as_millis() as u64 / 2);
    let (mid_dim, mid_off) = (dim(r.vcx), offset(r.vcx));
    assert!(
        0.05 < mid_dim && mid_dim < 0.59,
        "half way, the backdrop is dimming: {mid_dim}"
    );
    assert!(
        -SHEET_SLIDE < mid_off && mid_off < 0.,
        "half way, the sheet is sliding: {mid_off}"
    );

    frame(r.vcx, SHEET.as_millis() as u64);
    assert!(
        (dim(r.vcx) - 0.6).abs() < 0.01,
        "at rest the page is dimmed to 60%"
    );
    assert_eq!(offset(r.vcx), 0., "at rest against the right edge");
    let pending = r.vcx.update(|window, cx| window.simulate_next_frame(cx));
    assert_eq!(pending, 0, "a sheet at rest asks for no frames");

    let backdrop = r
        .vcx
        .update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some("Close tools panel"))
        .expect("the backdrop is still a named control");
    assert_eq!(backdrop.role(), Some(Role::Button));
}

#[gpui::test]
fn reduce_motion_shows_the_sheet_at_rest(cx: &mut gpui::TestAppContext) {
    let mut r = rig(cx);
    r.vcx.update(|_, cx| cx.set_reduce_motion(true));
    let tool = r.fix("Tool", false, true);
    r.dock(RIGHT, &[&tool], 400.);
    r.act(|a, _, cx| a.set_overlay(Some("Close tools panel".into()), cx));
    assert_eq!(offset(r.vcx), 0.);
    assert!((dim(r.vcx) - 0.6).abs() < 0.01, "dimmed at once");
}
