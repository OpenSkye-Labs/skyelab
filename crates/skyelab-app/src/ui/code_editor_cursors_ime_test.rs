//! Own UI kit, stage 6d-2b-1, criterion 6: an input method composition with several cursors runs as in
//! gpui-component's code editor: the extras go when the text is marked and the composition happens at the primary.
//! Compared after each commit (a reading taken mid-composition would type over the marked text).

use super::code_editor_cursor_steps::{Act, add_below, keys, step};
use super::code_editor_cursors::same;
use super::code_editor_steps::{Step, spec};
use gpui::TestAppContext;

const TEXT: &str = "let a = 1;\nlet b = 2;\nlet c = 3;\n";

#[gpui::test]
fn a_composition_drops_the_extras_and_runs_at_the_primary(cx: &mut TestAppContext) {
    let s = spec("rs", TEXT);
    let three = || {
        vec![
            step(Step::Line(0)),
            keys("right right right right"),
            add_below(),
            add_below(),
        ]
    };
    let mut v = three();
    // Then Left: after a commit theirs' Down takes a column from its last layout, a single-caret difference
    // the preview swap owns.
    v.extend([Act::Compose("n", "你"), keys("left")]);
    same(cx, &s, &v);
    // From selections, and from a primary that is not the first in the text.
    let mut v = vec![
        step(Step::Line(2)),
        keys("right"),
        keys(super::code_editor_cursor_steps::add_key("up")),
    ];
    v.extend([
        keys("shift-right shift-right"),
        Act::Compose("ka", "か"),
        keys("left"),
    ]);
    same(cx, &s, &v);
}
