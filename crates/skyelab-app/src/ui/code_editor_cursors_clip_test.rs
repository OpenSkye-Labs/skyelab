//! Own UI kit, stage 6d-2b-2, criterion 5: Cut and Paste with several cursors, as gpui-component's code editor: Cut
//! takes every selection (texts in order joined by line breaks; carets only empty the clipboard), Paste gives each
//! cursor its own line when the clipboard has as many lines as there are cursors, else the whole text at each.

use super::code_editor_cursor_steps::{Act, carets, click, keys, step};
use super::code_editor_cursors::same;
use super::code_editor_harness::cmd;
use super::code_editor_steps::{Step, spec};
use gpui::TestAppContext;

const TEXT: &str = "alpha one\nbeta two\ngamma three\ndelta\n";

fn with(mut v: Vec<Act>, more: &[Act]) -> Vec<Act> {
    v.extend_from_slice(more);
    v
}

#[gpui::test]
fn cut_takes_every_selection_and_paste_gives_them_back(cx: &mut TestAppContext) {
    let s = spec("rs", TEXT);
    same(
        cx,
        &s,
        &with(
            carets(0, 2, 2),
            &[
                keys("shift-right shift-right"),
                keys(cmd("x")),
                keys("right"),
                keys(cmd("v")),
            ],
        ),
    );
}

#[gpui::test]
fn paste_distributes_lines_only_when_the_counts_match(cx: &mut TestAppContext) {
    let s = spec("rs", TEXT);
    for clip in [
        "1\n2\n3",
        "1\n2",
        "1\n2\n3\n4",
        "zz",
        "1\n2\n",
        "\n\n",
        "1\r\n2\r\n3",
    ] {
        same(
            cx,
            &s,
            &with(carets(0, 3, 2), &[step(Step::Paste(clip)), keys("x")]),
        );
    }
    // Over selections, and over overlapping ones merged first.
    same(
        cx,
        &s,
        &with(
            carets(0, 1, 2),
            &[keys("shift-right"), step(Step::Paste("A\nB\nC"))],
        ),
    );
    same(
        cx,
        &s,
        &[
            step(Step::Line(0)),
            keys("shift-right shift-right shift-right"),
            click("alt", 0, 3),
            click("alt", 1, 1),
            step(Step::Paste("A\nB\nC")),
        ],
    );
}

#[gpui::test]
fn copied_selections_with_line_breaks_paste_whole(cx: &mut TestAppContext) {
    let s = spec("rs", TEXT);
    same(
        cx,
        &s,
        &[
            step(Step::Line(0)),
            click("alt", 2, 0),
            keys("shift-end shift-right"),
            keys(cmd("c")),
            keys("right"),
            keys(cmd("v")),
        ],
    );
}

#[gpui::test]
fn cut_with_carets_only_empties_the_clipboard(cx: &mut TestAppContext) {
    let s = spec("rs", TEXT);
    same(
        cx,
        &s,
        &with(
            carets(0, 2, 2),
            &[
                step(Step::Paste("seed")),
                keys(cmd("x")),
                keys(cmd("v")),
                keys("x"),
            ],
        ),
    );
}
