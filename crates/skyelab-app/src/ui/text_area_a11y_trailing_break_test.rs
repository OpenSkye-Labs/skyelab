//! A text area's text ending in a line break has an empty last line: it gets its own run, and the caret after the
//! break is on that run, where the field draws it (row 2), not at the end of line 1.

use super::text_input_a11y;

#[test]
fn a_trailing_line_break_opens_an_empty_last_run() {
    let runs = text_input_a11y::runs("one\n", 4, 4);
    assert_eq!(runs.run_texts(), ["one\n", ""], "one run per line, the empty last line included");
    assert_eq!(runs.selection_by_run(), ((1, 0), (1, 0)), "caret on the empty last line");
}
