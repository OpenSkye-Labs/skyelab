//! Own UI kit, stage 6d-2a, criterion 5: folds follow edits as in gpui-component's code editor: an edit above a fold
//! moves it, an edit on its lines (the header, inside it through "open at line", its `}` line) opens it, a Reload of
//! the same text keeps it, and in a text over 64 KiB the folds after the background parse lands match theirs.

use super::text_area_harness::redo;
use super::code_editor_fold_test::BLOCKS;
use super::code_editor_harness::{cmd, code_lines};
use super::code_editor_steps::{Step, keys, same, spec};
use gpui::TestAppContext;

fn ty(t: &'static str) -> Step {
    Step::Type(t)
}

#[gpui::test]
fn edits_move_or_open_folds(cx: &mut TestAppContext) {
    let watched: Vec<usize> = (0..19).collect();
    // Tall enough to hold the text: after a fold shrinks it, ours holds the scroll inside the text and theirs keeps
    // the old offset until the next scroll (the plan's named difference); this test is about which lines hide.
    let mut s = spec("rs", BLOCKS);
    s.height = 480.;
    same(
        cx,
        s,
        &[
            Step::Fold(3),
            Step::Fold(13),
            // Above both: a line more, then one less.
            Step::Line(0),
            keys("enter"),
            keys("backspace"),
            Step::Line(1),
            ty("z"),
            // The header of the first (still folded), then inside the second, then its `}` line.
            Step::Line(3),
            ty("y"),
            Step::Line(14),
            ty("x"),
            Step::Fold(13),
            Step::Line(16),
            ty("w"),
            Step::Fold(13),
            Step::Reload,
            keys(cmd("z")),
            keys(redo()),
            // A paste over a range from inside the closed fold (open at line 14) up into its header, its undo, then
            // everything deleted and undone.
            Step::Line(14),
            keys("shift-up"),
            Step::Paste("pasted\n"),
            keys(cmd("z")),
            Step::Fold(3),
            Step::Line(0),
            keys(cmd("a")),
            keys("backspace"),
            keys(cmd("z")),
            // Backspace and Delete at a fold's edges step over the hidden lines, so they delete them.
            Step::Fold(3),
            Step::Line(6),
            keys("backspace"),
            keys(cmd("z")),
            Step::Fold(3),
            Step::Line(3),
            keys("end delete"),
            keys(cmd("z")),
        ],
        &watched,
    );
}

#[gpui::test]
fn a_big_text_folds_after_its_background_parse(cx: &mut TestAppContext) {
    // 3,000 lines of four-line blocks: over 64 KiB, so both parse it in the background 150 ms after a change.
    let text = code_lines(3000);
    assert!(text.len() > 64 * 1024);
    let watched: Vec<usize> = (0..12).collect();
    same(
        cx,
        spec("rs", &text),
        &[
            Step::Fold(0),
            Step::Wait(200),
            Step::Fold(0),
            Step::Fold(4),
            Step::Line(1),
            keys("enter"),
            Step::Fold(9),
            Step::Wait(200),
            Step::Fold(9),
        ],
        &watched,
    );
}
