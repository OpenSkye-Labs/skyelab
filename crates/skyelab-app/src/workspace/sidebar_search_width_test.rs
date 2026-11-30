//! Acceptance (#93): the sidebar's thread search keeps a typed phrase readable. Below the width where it can share its
//! row, the field takes the whole row and Saved views, Projects and New thread sit under it, inside the sidebar, even
//! at the sidebar's minimum; a wide sidebar keeps one row with a field of at least 200 px.

use super::manage_harness::{Rig, rig};
use crate::ui::dock::DockPlacement;
use crate::ui::test_support::snapshots;
use gpui::{Bounds, Pixels, TestAppContext, VisualTestContext, px, size};

/// The navigation rail left of the sidebar.
const RAIL: f32 = 48.;
/// The search row's side padding (`px_2`, both sides).
const PAD: f32 = 16.;
/// The field's chrome around its typing area: border, padding, the search icon and its gap.
const CHROME: f32 = 40.;

fn setup(cx: &mut TestAppContext) -> (Rig, &mut VisualTestContext) {
    let (r, cx) = rig(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    cx.simulate_resize(size(px(1400.), px(800.)));
    cx.run_until_parked();
    (r, cx)
}

fn set_width(r: &Rig, w: f32, cx: &mut VisualTestContext) {
    r.ws.update_in(cx, |ws, window, cx| {
        ws.dock.update(cx, |dock, cx| {
            dock.set_dock_size(DockPlacement::Left, px(w), window, cx)
        })
    });
    cx.run_until_parked();
    let got = r.ws.read_with(cx, |ws, cx| {
        ws.dock.read(cx).dock_size(DockPlacement::Left).expect("a sidebar dock")
    });
    assert_eq!(got, px(w), "the sidebar is {w} px wide");
}

/// The bounds of the control a screen reader names `name`.
fn named(cx: &mut VisualTestContext, name: &str) -> Bounds<Pixels> {
    let all = cx.update(|window, _| snapshots(window));
    all.iter()
        .find(|s| s.label() == Some(name) && s.visible())
        .map(|s| s.bounds())
        .unwrap_or_else(|| {
            let names: Vec<_> = all.iter().filter_map(|s| s.label()).collect();
            panic!("no {name:?} in {names:?}")
        })
}

/// The field's typing area spans the row but for its chrome, and the three buttons sit below it, inside the sidebar.
fn field_has_the_row(r: &Rig, w: f32, cx: &mut VisualTestContext) {
    set_width(r, w, cx);
    let field = named(cx, "Search threads");
    let inner = w - PAD;
    assert!(
        f32::from(field.size.width) >= inner - CHROME && field.right() <= px(RAIL + w),
        "SEARCH_TOO_NARROW at {w} px: the typing area is {:?} of a {inner} px row",
        field.size.width
    );
    for name in ["Saved views", "Projects", "New thread"] {
        let b = named(cx, name);
        assert!(
            b.left() >= px(RAIL) && b.right() <= px(RAIL + w),
            "BUTTON_OUTSIDE at {w} px: {name} {b:?}"
        );
        assert!(b.top() >= field.bottom(), "{name} sits under the field at {w} px: {b:?} vs {field:?}");
    }
}

#[gpui::test]
fn the_field_has_its_own_row_at_the_default_width(cx: &mut TestAppContext) {
    let (r, cx) = setup(cx);
    field_has_the_row(&r, 256., cx);
}

#[gpui::test]
fn the_field_has_its_own_row_at_the_minimum_width(cx: &mut TestAppContext) {
    let (r, cx) = setup(cx);
    field_has_the_row(&r, 100., cx);
}

#[gpui::test]
fn a_wide_sidebar_keeps_one_row(cx: &mut TestAppContext) {
    let (r, cx) = setup(cx);
    set_width(&r, 420., cx);
    let field = named(cx, "Search threads");
    assert!(field.size.width >= px(200.), "{field:?}");
    let new = named(cx, "New thread");
    assert!(new.top() < field.bottom(), "one row: {new:?} beside {field:?}");
    assert!(new.right() <= px(RAIL + 420.));
}
