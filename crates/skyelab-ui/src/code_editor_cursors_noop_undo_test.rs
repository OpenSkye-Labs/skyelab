//! Own UI kit, stage 6d-2b-2, review finding F1: a multi-cursor delete where one caret has nothing to delete (at the
//! text's start or end) ends the run in gpui-component (`undo_manager.rs:104-109`), so the next delete is an undo
//! step of its own.

use super::code_editor_cursor_steps::{Act, carets, click, keys};
use super::code_editor_cursors::same;
use super::code_editor_harness::cmd;
use super::code_editor_steps::spec;
use gpui::TestAppContext;

fn with(mut v: Vec<Act>, more: &[Act]) -> Vec<Act> {
    v.extend_from_slice(more);
    v
}

#[gpui::test]
fn a_backspace_run_with_a_caret_at_zero_undoes_one_press_at_a_time(cx: &mut TestAppContext) {
    let s = spec("rs", "fn a(x) {\n    one(1);\n    two(2);\n}\n");
    same(
        cx,
        &s,
        &with(
            carets(0, 0, 2),
            &[
                keys("backspace"),
                keys("backspace"),
                keys(cmd("z")),
                keys(cmd("z")),
            ],
        ),
    );
}

#[gpui::test]
fn a_delete_run_with_a_caret_at_the_end_undoes_one_press_at_a_time(cx: &mut TestAppContext) {
    let s = spec("rs", "ab\ncd\nef");
    same(
        cx,
        &s,
        &with(
            carets(0, 1, 1),
            &[
                click("alt", 2, 2),
                keys("delete"),
                keys("delete"),
                keys(cmd("z")),
            ],
        ),
    );
}
