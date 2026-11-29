//! Own UI kit, stage 6d-2b-2, criterion 3: Enter with several cursors puts a line break and that cursor's own indent
//! at each, as gpui-component's code editor does (a level more after an opener, less before a closer Python dedents),
//! and never splits a bracket pair onto three lines.

use super::code_editor_cursor_steps::{carets, click, keys, step};
use super::code_editor_cursors::same;
use super::code_editor_steps::{Step, spec};
use gpui::TestAppContext;

#[gpui::test]
fn enter_indents_each_cursor_by_its_own_line(cx: &mut TestAppContext) {
    let s = spec("rs", "fn a() {\n    if x {\n        y\n}\n");
    same(
        cx,
        &s,
        &[
            step(Step::Line(0)),
            keys("end"),
            click("alt", 1, 10),
            click("alt", 2, 9),
            keys("enter"),
            keys("z"),
            keys("enter"),
        ],
    );
    same(
        cx,
        &s,
        &[
            step(Step::Line(1)),
            keys("right right"),
            click("alt", 2, 4),
            keys("shift-enter"),
        ],
    );
}

#[gpui::test]
fn enter_inside_pairs_does_not_split_with_several(cx: &mut TestAppContext) {
    let s = spec("rs", "a {}\nb []\nc ()\n");
    same(
        cx,
        &s,
        &[
            step(Step::Line(0)),
            keys("right right right"),
            click("alt", 1, 3),
            click("alt", 2, 3),
            keys("enter"),
            keys("q"),
        ],
    );
}

#[gpui::test]
fn python_dedents_before_a_closer_per_cursor(cx: &mut TestAppContext) {
    let s = spec(
        "py",
        "def f(a):\n    x = g(\n    1)\n    if a:\n        b\n",
    );
    same(
        cx,
        &s,
        &[
            step(Step::Line(2)),
            keys("right right right right right"),
            click("alt", 3, 9),
            click("alt", 0, 9),
            keys("enter"),
        ],
    );
    same(cx, &s, &[carets(3, 9, 1), vec![keys("enter")]].concat());
}
