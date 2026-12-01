//! #199 (an escape of #187): a table that scrolls sideways says so, as T3's `MarkdownTable` scroll fade does. The edge
//! with hidden columns fades while there's more to scroll; a table that fits draws no fade.

use super::markdown_draw_test::{frame, window};
use gpui::{Bounds, Pixels, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, point, px};

/// The reporter's table: a `file.ts:line` link, a test name and an inline-code assertion, in a side chat's lane.
const REPORTED: &str = "| File | Test name | Key assertion |\n|---|---|---|\n\
| [src/workspace/session_restore.ts:142](src/workspace/session_restore.ts:142) | restores the last open thread after a relaunch | `expect(restored.threadId).toBe(saved.threadId)` |\n\
| [src/workspace/composer_footer.ts:88](src/workspace/composer_footer.ts:88) | keeps the account chip whole at 900 pt | `expect(chip.width).toBeGreaterThan(60)` |\n";

fn fades(cx: &mut VisualTestContext) -> (Option<Bounds<Pixels>>, Option<Bounds<Pixels>>) {
    frame(cx);
    // The fades read the last layout's scroll: one more frame settles them.
    frame(cx);
    (cx.debug_bounds("own-table-fade-left"), cx.debug_bounds("own-table-fade-right"))
}

#[gpui::test]
fn a_wide_table_fades_the_edge_that_hides_columns(cx: &mut TestAppContext) {
    let (_view, cx) = window(cx, REPORTED, false, 291.);
    let table = cx.debug_bounds("own-table").expect("the table");
    let (left, right) = fades(cx);
    assert!(left.is_none(), "NO_LEFT_HIDDEN: at rest nothing hides on the left, but a fade is drawn: {left:?}");
    let right = right.expect("NO_CUE: the right edge hides columns but draws no fade (#199)");
    assert!(right.size.width >= px(20.), "THIN_CUE: the right fade is only {right:?}");
    assert!(
        (right.right() - table.right()).abs() <= px(1.5) && right.top() >= table.top() && right.bottom() <= table.bottom(),
        "the right fade {right:?} lies on the table's right edge, inside its frame {table:?}"
    );
    // Scrolled all the way: the left edge hides columns now, the right none.
    cx.simulate_event(ScrollEvent {
        position: table.center(),
        delta: ScrollDelta::Pixels(point(px(-5000.), px(0.))),
        ..Default::default()
    });
    let (left, right) = fades(cx);
    assert!(left.is_some(), "NO_CUE: scrolled to the end, the left edge hides columns but draws no fade");
    assert!(right.is_none(), "scrolled to the end, nothing hides on the right: {right:?}");
}

#[gpui::test]
fn a_table_that_fits_draws_no_fade(cx: &mut TestAppContext) {
    let (_view, cx) = window(cx, "| a | b |\n|---|---|\n| 1 | 2 |\n", false, 291.);
    assert_eq!(fades(cx), (None, None), "a table with nothing hidden draws no cue");
}
