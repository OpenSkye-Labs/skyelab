//! Acceptance (#173): the right dock floats over the page in overlay mode: the page keeps the whole width, the page
//! leaves the accessibility tree, and the backdrop is a named control that closes the dock.

use super::dock_engine_test::{RIGHT, rig};
use crate::test_support::snapshots;
use gpui::accesskit::Role;
use gpui::px;

#[gpui::test]
fn overlay_draws_over_the_center(cx: &mut gpui::TestAppContext) {
    let mut r = rig(cx);
    let tool = r.fix("Tool", false, true);
    r.dock(RIGHT, &[&tool], 400.);
    let inline = r.vcx.debug_bounds("content-Center").expect("center drawn");
    assert_eq!(
        inline.size.width,
        px(600.),
        "inline, the dock takes its 400 px"
    );
    r.act(|a, _, cx| a.set_overlay(Some("Close tools panel".into()), cx));
    // Past the slide-in (#180), on the test clock.
    r.vcx.executor().advance_clock(crate::motion::SHEET * 2);
    r.vcx.update(|window, _| window.refresh());
    r.drain();
    assert!(r.area.read_with(r.vcx, |a, _| a.is_overlay()));
    let center = r.vcx.debug_bounds("content-Center").expect("center drawn");
    let sheet = r
        .vcx
        .debug_bounds("content-Tool")
        .expect("the dock still draws");
    assert_eq!(
        center.size.width,
        px(1000.),
        "the page keeps the whole width"
    );
    assert!(
        sheet.left() < center.right(),
        "the dock {sheet:?} floats over the page {center:?}"
    );
    assert_eq!(sheet.right(), center.right(), "against the right edge");

    let tree = r.vcx.update(|window, _| snapshots(window));
    let shown = |prefix: &str| {
        tree.iter()
            .filter(|s| s.label().is_some_and(|l| l.starts_with(prefix)))
            .map(|s| !s.hidden())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        shown("Center"),
        [false],
        "the covered page is out of the accessibility tree"
    );
    assert_eq!(shown("Tool"), [true], "the sheet stays in it");

    r.act(|a, _, cx| a.set_overlay(None, cx));
    let back = r.vcx.debug_bounds("content-Center").expect("center drawn");
    assert_eq!(back.size.width, px(600.), "back beside the page");
}

#[gpui::test]
fn backdrop_press_closes_the_overlay(cx: &mut gpui::TestAppContext) {
    let mut r = rig(cx);
    let tool = r.fix("Tool", false, true);
    r.dock(RIGHT, &[&tool], 400.);
    r.act(|a, _, cx| a.set_overlay(Some("Close tools panel".into()), cx));
    let backdrop = r
        .vcx
        .update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some("Close tools panel"))
        .expect("the backdrop is a node named Close tools panel");
    assert_eq!(backdrop.role(), Some(Role::Button));
    // A click on the page's part of the backdrop (left of the sheet).
    r.vcx
        .simulate_click(gpui::point(px(100.), px(300.)), gpui::Modifiers::none());
    r.drain();
    let open = r.area.read_with(r.vcx, |a, _| a.is_dock_open(RIGHT));
    assert!(!open, "the backdrop closed the dock");
    assert!(!r.area.read_with(r.vcx, |a, _| a.is_overlay()));
}
