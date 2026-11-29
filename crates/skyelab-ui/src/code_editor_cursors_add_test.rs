//! Own UI kit, stage 6d-2b-1, criterion 1: the add-cursor keys add a caret a display row above or below each
//! selection's head as gpui-component's code editor does: the column kept (or clamped on a short line), nothing
//! added past the first or last row or onto a caret already there, folded lines skipped, soft-wrapped rows counted,
//! the view scrolled to the newest.

use super::code_editor_cursor_steps::{Act, add_above, add_below, keys, step};
use super::code_editor_cursors::same;
use super::code_editor_harness::Engine;
use super::code_editor_steps::{self, Step, spec};
use gpui::TestAppContext;

const TEXT: &str =
    "fn alpha(x: u32) {\n    let b = 2;\n}\nshort\nfn omega(y: u64) -> u64 {\n    y + 1\n}\n";

fn at(line: usize, col: usize) -> Vec<Act> {
    let mut v = vec![step(Step::Line(line))];
    v.extend((0..col).map(|_| keys("right")));
    v
}

#[gpui::test]
fn add_below_and_above_keep_the_column(cx: &mut TestAppContext) {
    let s = spec("rs", TEXT);
    // From the middle of line 0 down past the short line 3, then up from the primary.
    let mut steps = at(0, 10);
    steps.extend([
        add_below(),
        add_below(),
        add_below(),
        add_below(),
        add_above(),
    ]);
    same(cx, &s, &steps);
    // From the first and the last line: nothing to add beyond them.
    let mut steps = at(0, 2);
    steps.extend([add_above(), add_below()]);
    same(cx, &s, &steps);
    let mut steps = vec![step(Step::Line(6))];
    steps.extend([keys("end"), add_below(), add_below(), add_above()]);
    same(cx, &s, &steps);
}

#[gpui::test]
fn add_from_a_selection_and_from_several_cursors(cx: &mut TestAppContext) {
    let s = spec("rs", TEXT);
    // From a forward and a backward selection: the head is the source.
    let mut steps = at(4, 3);
    steps.extend([keys("shift-right shift-right"), add_below(), add_above()]);
    same(cx, &s, &steps);
    let mut steps = at(4, 6);
    steps.extend([keys("shift-left shift-left shift-left"), add_below()]);
    same(cx, &s, &steps);
    // Two cursors each add one; then up again lands on lines that already have a caret.
    let mut steps = at(1, 4);
    steps.extend([add_below(), add_below(), add_above(), add_above()]);
    same(cx, &s, &steps);
}

#[gpui::test]
fn add_skips_folded_lines_and_counts_wrapped_rows(cx: &mut TestAppContext) {
    // Line 0's block folded: a caret added below its header lands on the `}` line.
    let s = spec("rs", TEXT);
    let mut steps = vec![step(Step::Fold(0))];
    steps.extend(at(0, 3));
    steps.extend([add_below(), add_below(), add_above()]);
    same(cx, &s, &steps);
    // A narrow box wraps line 0: below goes to its second row first.
    let mut s = spec(
        "rs",
        "let first_line_is_long = alpha + beta + gamma + delta;\nnext\n",
    );
    s.width = 180.;
    let mut steps = at(0, 5);
    steps.extend([add_below(), add_below(), add_below(), keys("down")]);
    same(cx, &s, &steps);
}

#[gpui::test]
fn adding_below_the_view_scrolls_to_the_newest(cx: &mut TestAppContext) {
    let text = super::code_editor_harness::code_lines(60);
    let mut s = spec("rs", &text);
    s.height = 160.;
    let steps: Vec<code_editor_steps::Step> = vec![Step::Line(6), Step::Keys("right right".into())]
        .into_iter()
        .chain((0..8).map(|_| Step::Keys(super::code_editor_cursor_steps::add_key("down"))))
        .collect();
    let watched: Vec<usize> = (0..20).collect();
    let theirs = code_editor_steps::run(cx, s.clone(), Engine::Theirs, &steps, &watched);
    crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"))
        .check("theirs", format!("{theirs:?}"));
    let ours = code_editor_steps::run(cx, s.clone(), Engine::Ours, &steps, &watched);
    for (i, (o, t)) in ours.iter().zip(&theirs).enumerate() {
        assert_eq!(o.2, t.2, "line tops after step {i} ({:?})", steps[i]);
    }
}
