//! Own UI kit, stage 6d-2b-1, review proof: Down from a selection that ends at a soft-wrapped row's end.

use super::code_editor_cursor_steps::{keys, step};
use super::code_editor_cursors::same;
use super::code_editor_steps::{Step, spec};
use gpui::TestAppContext;

#[gpui::test]
fn down_from_a_selection_ending_at_a_wrapped_rows_end(cx: &mut TestAppContext) {
    let mut s = spec(
        "rs",
        "let first_line_is_long = alpha + beta + gamma + delta;\nnext\n",
    );
    s.width = 180.;
    same(
        cx,
        &s,
        &[step(Step::Line(0)), keys("shift-end"), keys("down")],
    );
}
