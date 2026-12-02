//! Acceptance (#238.6): the focused diff line's ring spans the whole row, gutter and code, not only the two
//! line-number columns. The kit records each ring it draws under `focus-ring`.

use super::changes_keys_test::{changes_open, tab_to};
use gpui::{TestAppContext, px};

#[gpui::test]
fn the_diff_lines_ring_spans_the_row(cx: &mut TestAppContext) {
    let (_view, cx) = changes_open(cx);
    tab_to(cx, "a diff line", |_, name| name.starts_with("Comment on "));
    cx.simulate_keystrokes("down");
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let gutter = (0..64)
        .find_map(|row| cx.debug_bounds(Box::leak(format!("diff-gutter-{row}").into_boxed_str())))
        .expect("a gutter");
    let ring = cx.debug_bounds("focus-ring").expect("the focused line draws a ring");
    assert!(
        ring.size.width > gutter.size.width + px(100.),
        "GUTTER_ONLY: the ring {ring:?} covers only the gutter {gutter:?}"
    );
}
