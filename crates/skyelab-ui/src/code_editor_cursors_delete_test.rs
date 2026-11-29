//! Own UI kit, stage 6d-2b-2, criterion 2: the deletes with several cursors run at each, as in gpui-component's code
//! editor: a selection deletes itself, a caret its key's reach (a character, a word, to the line's start or end, the
//! line break at a line's edge), deletes that meet join into one caret, and a pair is not deleted whole.

use super::code_editor_cursor_steps::{Act, carets, click, keys, step};
use super::code_editor_cursors::same;
use super::code_editor_harness::cmd;
use super::code_editor_steps::{Step, spec};
use gpui::TestAppContext;

const TEXT: &str = "fn a(x) {\n    one(1);\n    two(2);\n}\nab\n";

fn word(k: &str) -> String {
    match cfg!(target_os = "macos") {
        true => format!("alt-{k}"),
        false => format!("ctrl-{k}"),
    }
}

fn with(mut v: Vec<Act>, more: &[Act]) -> Vec<Act> {
    v.extend_from_slice(more);
    v
}

#[gpui::test]
fn character_and_word_deletes_run_at_every_caret(cx: &mut TestAppContext) {
    let s = spec("rs", TEXT);
    same(
        cx,
        &s,
        &with(
            carets(0, 6, 2),
            &[keys("backspace"), keys("backspace"), keys("delete")],
        ),
    );
    same(
        cx,
        &s,
        &with(
            carets(1, 8, 1),
            &[keys(word("backspace")), keys(word("delete"))],
        ),
    );
    // At line starts Backspace joins lines; at line ends Delete does.
    same(
        cx,
        &s,
        &with(carets(1, 0, 2), &[keys("backspace"), keys("backspace")]),
    );
    same(
        cx,
        &s,
        &with(
            carets(0, 0, 2),
            &[keys("end"), keys("delete"), keys("delete")],
        ),
    );
}

#[gpui::test]
fn line_deletes_run_at_every_caret(cx: &mut TestAppContext) {
    if !cfg!(target_os = "macos") {
        return; // Delete to the line's start and end are bound on macOS only.
    }
    let s = spec("rs", TEXT);
    same(
        cx,
        &s,
        &with(
            carets(1, 6, 1),
            &[keys(cmd("backspace")), keys(cmd("backspace"))],
        ),
    );
    same(
        cx,
        &s,
        &with(carets(1, 6, 1), &[keys(cmd("delete")), keys(cmd("delete"))]),
    );
}

#[gpui::test]
fn selections_delete_themselves_and_meeting_deletes_join(cx: &mut TestAppContext) {
    let s = spec("rs", TEXT);
    // Two carets in one word: their word deletes overlap and join.
    same(
        cx,
        &s,
        &[
            step(Step::Line(1)),
            keys("right right right right right right"),
            click("alt", 1, 7),
            keys(word("backspace")),
            keys("x"),
        ],
    );
    // A selection and a caret together.
    same(
        cx,
        &s,
        &[
            step(Step::Line(1)),
            keys("shift-right shift-right shift-right"),
            click("alt", 2, 6),
            keys("backspace"),
            keys("delete"),
        ],
    );
    // Two adjacent carets: their deletes meet and leave one caret.
    same(
        cx,
        &s,
        &[
            step(Step::Line(4)),
            keys("right"),
            click("alt", 4, 2),
            keys("backspace"),
            keys("x"),
        ],
    );
    same(
        cx,
        &s,
        &[
            step(Step::Line(4)),
            click("alt", 4, 1),
            keys("delete"),
            keys("x"),
        ],
    );
    // A caret at the text's start and one below it; then one at the end and one above.
    same(
        cx,
        &s,
        &with(carets(0, 0, 1), &[keys("backspace"), keys("x")]),
    );
    same(
        cx,
        &s,
        &[
            step(Step::Line(4)),
            keys("end"),
            click("alt", 5, 0),
            keys("delete"),
            keys("backspace"),
        ],
    );
}

#[gpui::test]
fn backspace_in_a_pair_deletes_one_character_with_several(cx: &mut TestAppContext) {
    let s = spec("rs", "f()\ng()\n");
    same(
        cx,
        &s,
        &with(carets(0, 2, 1), &[keys("backspace"), keys("backspace")]),
    );
}
