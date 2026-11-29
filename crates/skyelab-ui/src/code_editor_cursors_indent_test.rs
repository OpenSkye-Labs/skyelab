//! Own UI kit, stage 6d-2b-2, criterion 4: Tab, Shift-Tab and the block keys with several cursors, as gpui-component's
//! code editor: carets alone indent at each caret and outdent each line once; any selection, or the block keys, make
//! it whole lines over every selection's lines; nothing is merged after.

use super::text_area_harness::redo;
use super::code_editor_cursor_steps::{Act, carets, click, keys, step};
use super::code_editor_cursors::same;
use super::code_editor_harness::cmd;
use super::code_editor_steps::{Step, spec};
use gpui::TestAppContext;

const TEXT: &str = "fn a() {\nlet x = 1;\n    let y = 2;\n      z;\n}\n";

fn with(mut v: Vec<Act>, more: &[Act]) -> Vec<Act> {
    v.extend_from_slice(more);
    v
}

#[gpui::test]
fn tab_and_shift_tab_at_carets(cx: &mut TestAppContext) {
    let s = spec("rs", TEXT);
    same(
        cx,
        &s,
        &with(
            carets(1, 2, 2),
            &[
                keys("tab"),
                keys("tab"),
                keys("shift-tab"),
                keys("shift-tab"),
                keys("shift-tab"),
                keys("x"),
            ],
        ),
    );
    // Two carets on one line: Shift-Tab outdents the line once, then Tab indents at each.
    same(
        cx,
        &s,
        &[
            step(Step::Line(2)),
            keys("right right right right right right"),
            click("alt", 2, 8),
            keys("shift-tab"),
            keys("tab"),
            keys("x"),
        ],
    );
    // Unindented lines: Shift-Tab changes nothing.
    same(
        cx,
        &s,
        &with(carets(0, 1, 1), &[keys("shift-tab"), keys("x")]),
    );
}

#[gpui::test]
fn indent_leaves_touching_selections_apart(cx: &mut TestAppContext) {
    let s = spec("rs", TEXT);
    let undo = || keys(cmd("z"));
    let redo = || keys(redo());
    // A caret on a selection's end: the block indent maps both and leaves them touching; undo and redo merge.
    same(
        cx,
        &s,
        &[
            step(Step::Line(1)),
            keys("shift-right shift-right shift-right"),
            click("alt", 1, 3),
            keys("tab"),
            keys("shift-tab"),
            undo(),
            redo(),
        ],
    );
    // Carets at columns 0 and 1 of an indented line: Shift-Tab leaves both at column 0.
    same(
        cx,
        &s,
        &[
            step(Step::Line(2)),
            click("alt", 2, 1),
            keys("shift-tab"),
            undo(),
            redo(),
            keys("x"),
        ],
    );
}

#[gpui::test]
fn a_selection_or_the_block_keys_indent_whole_lines(cx: &mut TestAppContext) {
    let s = spec("rs", TEXT);
    same(
        cx,
        &s,
        &[
            step(Step::Line(1)),
            keys("shift-right shift-right shift-right"),
            click("alt", 3, 7),
            keys("tab"),
            keys("shift-tab"),
            keys("shift-tab"),
        ],
    );
    // A selection ending at a line's column 0 counts that line too.
    same(
        cx,
        &s,
        &[
            step(Step::Line(1)),
            keys("shift-down"),
            click("alt", 3, 0),
            keys("tab"),
            keys("x"),
        ],
    );
    same(
        cx,
        &s,
        &with(
            carets(1, 3, 2),
            &[keys(cmd("]")), keys(cmd("]")), keys(cmd("[")), keys("x")],
        ),
    );
    // Two carets on one line indent it once by the block key.
    same(
        cx,
        &s,
        &[
            step(Step::Line(2)),
            keys("right"),
            click("alt", 2, 7),
            keys(cmd("]")),
            keys(cmd("[")),
            keys(cmd("[")),
            keys(cmd("[")),
        ],
    );
}
