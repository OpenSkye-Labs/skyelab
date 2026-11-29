//! Own UI kit, stage 6d-2b-2, criterion 6: undo and redo of an edit at several cursors, as gpui-component's code
//! editor: one step per edit (a run of typing or of deletes one step), every cursor put back where it was before
//! (redo: after), a move or an added cursor ending the run.

use super::code_editor_cursor_steps::{Act, add_below, carets, keys, step};
use super::code_editor_cursors::same;
use super::code_editor_harness::cmd;
use super::code_editor_steps::{Step, spec};
use gpui::TestAppContext;

const TEXT: &str = "fn a(x) {\n    one(1);\n    two(2);\n}\n";

fn undo() -> Act {
    keys(cmd("z"))
}

fn redo() -> Act {
    keys(super::text_area_harness::redo())
}

fn with(mut v: Vec<Act>, more: &[Act]) -> Vec<Act> {
    v.extend_from_slice(more);
    v
}

#[gpui::test]
fn a_typing_run_is_one_step_and_puts_every_cursor_back(cx: &mut TestAppContext) {
    let s = spec("rs", TEXT);
    same(
        cx,
        &s,
        &with(
            carets(0, 3, 2),
            &[keys("a b c"), undo(), redo(), undo(), keys("q")],
        ),
    );
    // A move ends the run, even one that comes back to where typing would go on.
    same(
        cx,
        &s,
        &with(
            carets(0, 3, 2),
            &[
                keys("a b"),
                keys("left right"),
                keys("c"),
                undo(),
                undo(),
                redo(),
            ],
        ),
    );
    same(
        cx,
        &s,
        &with(
            carets(0, 3, 1),
            // An added cursor and Escape end it too, though the next run has as many cursors at the same places.
            &[
                keys("a"),
                add_below(),
                keys("escape"),
                add_below(),
                keys("b"),
                undo(),
                undo(),
                redo(),
                redo(),
            ],
        ),
    );
    // A single caret's typing, then several: two steps.
    same(
        cx,
        &s,
        &[
            step(Step::Line(0)),
            keys("a"),
            add_below(),
            keys("b"),
            undo(),
            undo(),
        ],
    );
}

#[gpui::test]
fn deletes_and_other_edits_undo_as_one_step(cx: &mut TestAppContext) {
    let s = spec("rs", TEXT);
    // A delete over a selection stands alone: the Backspace after it is a step of its own.
    same(
        cx,
        &s,
        &[
            step(Step::Line(1)),
            keys("shift-right shift-right shift-right"),
            super::code_editor_cursor_steps::click("alt", 2, 6),
            keys("backspace"),
            keys("backspace"),
            undo(),
        ],
    );
    same(
        cx,
        &s,
        &with(
            carets(1, 8, 2),
            &[keys("backspace backspace backspace"), undo(), redo()],
        ),
    );
    same(
        cx,
        &s,
        &with(carets(1, 3, 2), &[keys("delete delete"), undo(), redo()]),
    );
    same(
        cx,
        &s,
        &with(
            carets(1, 3, 2),
            &[
                keys("shift-right shift-right"),
                keys("backspace"),
                undo(),
                redo(),
            ],
        ),
    );
    same(
        cx,
        &s,
        &with(
            carets(0, 9, 1),
            &[keys("enter"), keys("x"), undo(), undo(), redo()],
        ),
    );
    same(
        cx,
        &s,
        &with(
            carets(1, 2, 2),
            &[
                keys("tab"),
                undo(),
                redo(),
                keys("shift-right"),
                keys("tab"),
                undo(),
            ],
        ),
    );
    same(
        cx,
        &s,
        &with(
            carets(1, 4, 2),
            &[
                keys("shift-right shift-right"),
                keys(cmd("x")),
                undo(),
                redo(),
            ],
        ),
    );
    same(
        cx,
        &s,
        &with(
            carets(1, 4, 2),
            &[step(Step::Paste("P\nQ\nR")), undo(), redo(), undo()],
        ),
    );
}
