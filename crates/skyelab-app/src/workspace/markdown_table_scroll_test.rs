//! #187: a table whose columns can't fit the panel without breaking words scrolls sideways (T3's scroll container)
//! instead of crushing its cells; a table that fits doesn't scroll, and a vertical wheel over a wide table still
//! scrolls the timeline.

use super::markdown_draw_test::{frame, window};
use super::markdown_table_narrow_test::WIDE;
use gpui::{Bounds, Pixels, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, point, px};

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    frame(cx);
    cx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} is drawn"))
}

#[gpui::test]
fn a_table_too_wide_for_the_panel_scrolls_sideways(cx: &mut TestAppContext) {
    let (_view, cx) = window(cx, WIDE, false, 291.);
    let table = bounds(cx, "own-table");
    let content = bounds(cx, "own-table-content");
    assert!(content.size.width > table.size.width, "content {content:?} is wider than its frame {table:?}");
    cx.simulate_event(ScrollEvent {
        position: table.center(),
        delta: ScrollDelta::Pixels(point(px(-80.), px(0.))),
        ..Default::default()
    });
    let moved = bounds(cx, "own-table-content");
    assert!(moved.left() < content.left(), "a sideways wheel scrolls the cells: {content:?} -> {moved:?}");
    let frame_after = bounds(cx, "own-table");
    assert_eq!(frame_after, table, "the frame stays put");
}

#[gpui::test]
fn a_table_that_fits_does_not_scroll(cx: &mut TestAppContext) {
    let (_view, cx) = window(cx, "| a | b |\n|---|---|\n| 1 | 2 |\n", false, 291.);
    let table = bounds(cx, "own-table");
    let content = bounds(cx, "own-table-content");
    // The frame's 1 px border sits around the content.
    assert!(
        (table.size.width - content.size.width - px(2.)).abs() < px(0.5),
        "content {content:?} fills its frame {table:?}"
    );
}

/// In the timeline, a vertical wheel over a wide table scrolls the timeline (the table scrolls on x only).
#[cfg(unix)]
#[gpui::test]
fn a_vertical_wheel_over_a_wide_table_scrolls_the_timeline(cx: &mut TestAppContext) {
    use super::thread_model::Item;
    let bin = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = super::claude_folded_turns_test::one_view(cx, skyelab_core::Provider::Claude, bin, None);
    let mut items: Vec<Item> = (0..40).map(|i| Item::Text(format!("Line {i} before."))).collect();
    items.push(Item::Text(WIDE.into()));
    items.push(Item::Text("After the table.".into()));
    // As narrow as the tools panel's lane, so the table is wider than the timeline.
    cx.simulate_resize(gpui::size(px(360.), px(800.)));
    let handle = cx.update(|window, _| window.window_handle());
    one.view.update(cx, |v, cx| {
        v.items = items.into();
        v.lists.reset(v.items.len(), cx);
        v.lists.glide_to_end(handle);
        cx.notify();
    });
    cx.run_until_parked();
    let table = bounds(cx, "own-table");
    // Scrolled sideways a little first, so a wheel turned into a sideways one would show.
    cx.simulate_event(ScrollEvent {
        position: table.center(),
        delta: ScrollDelta::Pixels(point(px(-80.), px(0.))),
        ..Default::default()
    });
    let (table, content) = (bounds(cx, "own-table"), bounds(cx, "own-table-content"));
    assert!(content.left() < table.left(), "the table scrolled sideways: {table:?} {content:?}");
    cx.simulate_event(ScrollEvent {
        position: table.center(),
        delta: ScrollDelta::Pixels(point(px(0.), px(120.))),
        ..Default::default()
    });
    let (after, content_after) = (bounds(cx, "own-table"), bounds(cx, "own-table-content"));
    assert!(after.top() > table.top(), "the timeline scrolled: {table:?} -> {after:?}");
    assert_eq!(
        content_after.left() - after.left(),
        content.left() - table.left(),
        "a vertical wheel leaves the table's sideways scroll alone"
    );
}
