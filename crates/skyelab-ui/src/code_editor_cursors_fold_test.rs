//! Own UI kit, stage 6d-2b-2, criterion 7: an edit at several cursors opens the folds each cursor's edit touches and
//! moves the others, as gpui-component's code editor (compared by every watched line's drawn top), and undo too.

use super::code_editor_cursor_steps::{Act, add_key, step};
use super::code_editor_cursors;
use super::code_editor_fold_test::BLOCKS;
use super::code_editor_harness::cmd;
use super::code_editor_steps::{Step, keys, same, spec};
use gpui::TestAppContext;

fn steps(add_from: usize, edit: &str) -> Vec<Step> {
    let add = add_key("down");
    vec![
        Step::Fold(13),
        Step::Fold(3),
        Step::Line(add_from),
        keys(add.clone()),
        keys(add),
        keys(edit),
        keys(edit),
        keys(cmd("z")),
    ]
}

#[gpui::test]
fn edits_at_every_cursor_open_the_folds_they_touch(cx: &mut TestAppContext) {
    let mut s = spec("rs", BLOCKS);
    s.height = 480.;
    let watched: Vec<usize> = (0..17).collect();
    // Three carets from lines 0, 1 and 2 (above the first fold, reaching its header and past it), and from 9 and 8
    // (between the folds).
    for (from, edit) in [(0, "x"), (1, "x"), (2, "backspace"), (9, "x"), (8, "enter")] {
        let steps = steps(from, edit);
        same(cx, s.clone(), &steps, &watched);
        let acts: Vec<Act> = steps.into_iter().map(step).collect();
        code_editor_cursors::same(cx, &s, &acts);
    }
}
