//! Own UI kit, stage 4b (.agent/plans/2026-11-29-own-ui-kit-command-list.md), criterion 5: typing a query after
//! moving the highlight puts it back on the first (best) row.

use super::palette_test::{open, setup};
use super::threads_test::test_backend;
use crate::palette::OPEN_PALETTE_KEY;
use gpui::TestAppContext;

#[gpui::test]
fn typing_resets_the_highlight_to_the_first_row(cx: &mut TestAppContext) {
    setup(cx);
    let (_ws, cx) = open(test_backend(), cx);
    cx.simulate_keystrokes(OPEN_PALETTE_KEY);
    cx.run_until_parked();
    cx.simulate_keystrokes("down");
    cx.run_until_parked();
    cx.simulate_input("e");
    cx.run_until_parked();
    let s = cx.update(|_, cx| crate::palette::shown(cx)).expect("a palette is open");
    assert!(s.rows.len() > 1, "the query keeps several rows: {s:?}");
    assert_eq!(s.selected, Some(0), "HIGHLIGHT_NOT_RESET after typing: {s:?}");
}
