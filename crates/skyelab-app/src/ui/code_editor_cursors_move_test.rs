//! Own UI kit, stage 6d-2b-1, criterion 2: with several cursors every move and select runs over all of them, each
//! from its own column, and cursors that meet merge, as in gpui-component's code editor; the moves to the text's
//! ends, Select All, "open at line" and a Reload collapse to one.

use super::code_editor_cursor_steps::{Act, add_below, keys, step};
use super::code_editor_cursors::same;
use super::code_editor_harness::cmd;
use super::code_editor_steps::{Step, spec};
use gpui::TestAppContext;

const TEXT: &str =
    "fn alpha(x: u32) {\n    let b = 2;\n}\nshort\nfn omega(y: u64) -> u64 {\n    y + 1\n}\n";

/// Three carets at column `col` of lines 0, 1 and 2.
fn three(col: usize) -> Vec<Act> {
    let mut v = vec![step(Step::Line(0))];
    v.extend((0..col).map(|_| keys("right")));
    v.extend([add_below(), add_below()]);
    v
}

fn with(col: usize, more: &[&str]) -> Vec<Act> {
    let mut v = three(col);
    v.extend(more.iter().map(|k| keys(*k)));
    v
}

#[gpui::test]
fn moves_run_over_every_cursor(cx: &mut TestAppContext) {
    let s = spec("rs", TEXT);
    let alt = |k: &str| {
        if cfg!(target_os = "macos") {
            format!("alt-{k}")
        } else {
            format!("ctrl-{k}")
        }
    };
    same(
        cx,
        &s,
        &with(
            5,
            &[
                "left", "right", "right", "up", "down", "down", "pageup", "pagedown",
            ],
        ),
    );
    same(
        cx,
        &s,
        &with(5, &["home", "home", "end", "end", "down", "up"]),
    );
    same(
        cx,
        &s,
        &with(5, &[&alt("left"), &alt("right"), &alt("right")]),
    );
    // A selection moves from its side; Up from a selection takes the column one character before its start.
    same(
        cx,
        &s,
        &with(
            5,
            &[
                "shift-right shift-right",
                "up",
                "shift-right",
                "down",
                "shift-left",
                "pagedown",
            ],
        ),
    );
}

#[gpui::test]
fn selects_run_over_every_cursor_and_merge(cx: &mut TestAppContext) {
    let s = spec("rs", TEXT);
    let sel_word = if cfg!(target_os = "macos") {
        "alt-shift-right"
    } else {
        "ctrl-shift-right"
    };
    same(
        cx,
        &s,
        &with(
            3,
            &[
                "shift-right",
                "shift-left shift-left",
                "shift-down",
                "shift-up",
                sel_word,
                &sel_word.replace("right", "left"),
                &sel_word.replace("right", "left"),
            ],
        ),
    );
    same(cx, &s, &with(3, &["shift-end", "shift-home", "shift-home"]));
    // Each selection grows down into the next one's line: they meet and merge, the primary first.
    same(cx, &s, &with(3, &["shift-down", "shift-down", "left"]));
    // Selecting to the text's ends extends every selection, so all merge into one.
    same(cx, &s, &with(3, &[&cmd("shift-down")]));
    same(cx, &s, &with(3, &[&cmd("shift-up")]));
}

#[gpui::test]
fn cursors_that_meet_merge(cx: &mut TestAppContext) {
    let s = spec("rs", TEXT);
    // Left at the line starts: carets run into the line breaks before them, then Up from the first row.
    same(cx, &s, &with(1, &["left", "left", "left", "up", "up"]));
    // Right at the line ends: each caret steps onto the next line's start.
    same(cx, &s, &with(0, &["end", "right", "right"]));
    // Touching selections (one ends where the next starts) join.
    same(cx, &s, &with(0, &["end", "shift-right", "shift-right"]));
}

#[gpui::test]
fn some_moves_collapse_to_one(cx: &mut TestAppContext) {
    let s = spec("rs", TEXT);
    let cmd_up = if cfg!(target_os = "macos") {
        cmd("up")
    } else {
        "ctrl-home".into()
    };
    let cmd_down = if cfg!(target_os = "macos") {
        cmd("down")
    } else {
        "ctrl-end".into()
    };
    same(cx, &s, &with(3, &[&cmd_up]));
    same(cx, &s, &with(3, &[&cmd_down]));
    same(cx, &s, &with(3, &[&cmd("a"), "left"]));
    let mut v = three(3);
    v.extend([step(Step::Line(4)), keys("down")]);
    same(cx, &s, &v);
    let mut v = three(3);
    v.extend([step(Step::Reload), keys("down")]);
    same(cx, &s, &v);
}

#[gpui::test]
fn moves_over_folds_and_wrapped_rows(cx: &mut TestAppContext) {
    // Line 4's block folded: carets on lines 3 and 4 move down over the hidden line together.
    let s = spec("rs", TEXT);
    let mut v = vec![
        step(Step::Fold(4)),
        step(Step::Line(3)),
        keys("right right"),
    ];
    v.extend([
        add_below(),
        keys("down"),
        keys("down"),
        keys("up"),
        keys("left"),
        keys("right"),
    ]);
    same(cx, &s, &v);
    // End then Down on a wrapped row: each caret takes the next row's start, the primary keeps its line end.
    let mut s = spec(
        "rs",
        "let first_line_is_long = alpha + beta + gamma;\nlet second_line_is_long = one + two + three;\n",
    );
    s.width = 330.;
    let mut v = vec![step(Step::Line(0)), keys("right")];
    v.extend([
        add_below(),
        keys("end"),
        keys("down"),
        keys("end"),
        keys("end"),
        keys("up"),
        keys("home"),
        keys("home"),
        keys("down"),
    ]);
    same(cx, &s, &v);
}

#[gpui::test]
fn pages_move_selections_from_their_heads(cx: &mut TestAppContext) {
    // A page lands inside the text: a selection moves from its head (forward and backward), not from a side.
    let mut s = spec("rs", &super::code_editor_harness::code_lines(40));
    s.height = 200.;
    for sel in ["shift-right shift-right shift-right", "shift-left shift-left"] {
        let mut v = vec![step(Step::Line(12)), keys("right right right right")];
        v.extend([add_below(), keys(sel), keys("pagedown"), keys(sel), keys("pageup")]);
        same(cx, &s, &v);
    }
}
