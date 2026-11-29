//! Own UI kit, stage 6d-2a, criteria 3 and 4: our code editor folds brace blocks as gpui-component's code editor did
//! for the file preview. The blocks that fold (braces outside quotes and `//` or `#` comments, at least two lines
//! apart), the gutter spots a press folds or unfolds from (swept 1 px at a time across and down a line's gutter),
//! the lines a fold hides (between its `{` and `}` lines), and where the caret goes on keys around a fold all match
//! theirs. A language syntect doesn't know has nothing to fold.

use super::code_editor_harness::{Engine, Host, box_bounds, open};
use super::code_editor_steps::{Step, keys, line_top, press, same, spec};
use gpui::{Entity, Pixels, TestAppContext, VisualTestContext, point, px};

pub(super) const BLOCKS: &str = "fn outer() {
    let s = \"{\";
    // { a comment
    if a {
        b();
        c();
    }
    let t = 1;
}
fn two() {
}
fn one() { x }
#[cfg(x)] mod m {
fn sib() {
    a();
    b();
}
";

const LINES: usize = 17;

fn all_lines() -> Vec<usize> {
    (0..LINES).collect()
}

fn tops(view: &Entity<Host>, vcx: &mut VisualTestContext) -> Vec<Option<Pixels>> {
    (0..LINES).map(|l| line_top(view, vcx, l)).collect()
}

/// Presses across each line's gutter (x, 1 px apart, at the row's middle) and down lines 0 and 3 (y, 1 px apart,
/// at three x's): whether each press changed which lines are drawn, and the selection after it (a press that misses
/// the chevron goes to the text as theirs does).
fn presses(
    cx: &mut TestAppContext,
    engine: Engine,
    language: &'static str,
) -> Vec<(usize, i32, i32, bool, (usize, usize))> {
    let mut s = spec(language, BLOCKS);
    s.engine = engine;
    let (view, vcx) = open(cx, s);
    let left = box_bounds(vcx).left();
    let mut out = Vec::new();
    let mut probe = |vcx: &mut VisualTestContext, line: usize, x: Pixels, y: Pixels| {
        let before = tops(&view, vcx);
        press(vcx, point(x, y));
        let changed = tops(&view, vcx) != before;
        out.push((
            line,
            f32::from(x - left) as i32,
            f32::from(y) as i32,
            changed,
            super::code_editor_harness::selection(&view, vcx),
        ));
    };
    let rows: Vec<_> = (0..LINES)
        .map(|l| {
            let at = super::code_editor_steps::line_start(BLOCKS, l);
            super::code_editor_harness::bounds_of(&view, vcx, at..at + 1)
        })
        .collect();
    for (line, b) in rows.iter().enumerate() {
        let Some(b) = b else { continue };
        let mut x = left + px(1.);
        while x < b.left() {
            probe(vcx, line, x, b.center().y);
            x += px(1.);
        }
    }
    for line in [0, 3] {
        let Some(b) = rows[line] else { continue };
        for dx in [16., 10., 4.] {
            let x = b.left() - px(dx);
            let mut y = b.top() - px(4.);
            while y < b.bottom() + px(4.) {
                probe(vcx, line, x, y);
                y += px(1.);
            }
        }
    }
    out
}

#[gpui::test]
fn chevron_presses_match(cx: &mut TestAppContext) {
    for language in ["rs", "txt", ""] {
        let theirs = presses(cx, Engine::Theirs, language);
        let ours = presses(cx, Engine::Ours, language);
        assert_eq!(
            theirs.len(),
            ours.len(),
            "{language}: the same rows were drawn"
        );
        for (o, t) in ours.iter().zip(&theirs) {
            assert_eq!(
                o, t,
                "{language}: (line, x, y, folded or unfolded, selection)"
            );
        }
        if language == "rs" {
            assert!(theirs.iter().any(|p| p.3), "theirs folds something");
        }
    }
}

#[gpui::test]
fn folded_rows_and_keys_match(cx: &mut TestAppContext) {
    let around = |line: usize| {
        vec![
            Step::Line(line),
            keys("down"),
            keys("down"),
            keys("up"),
            keys("up"),
            keys("end"),
            keys("right"),
            keys("left"),
            keys("home"),
            keys("shift-down"),
        ]
    };
    let mut steps = vec![Step::Fold(3), Step::Fold(13)];
    for line in [2, 3, 6, 7, 12, 13, 16] {
        steps.extend(around(line));
    }
    // The outer block over the folded inner one, then unfolded again.
    steps.extend([
        Step::Fold(0),
        Step::Line(9),
        keys("up up"),
        keys("pageup"),
        keys("pagedown"),
    ]);
    // Clicks and drags below and between folds land on the line drawn there.
    steps.extend([
        Step::Click(7, 5),
        Step::Click(8, 0),
        Step::Click(16, 0),
        Step::Drag((2, 3), (7, 6)),
        Step::Drag((16, 0), (12, 4)),
    ]);
    steps.extend([Step::Fold(0), Step::Fold(3), Step::Line(4), keys("right")]);
    same(cx, spec("rs", BLOCKS), &steps, &all_lines());
}

#[gpui::test]
fn folds_in_a_wrapped_text_match(cx: &mut TestAppContext) {
    let long = format!(
        "fn wide() {{\n    let a = \"{}\";\n    b();\n}}\nafter",
        "w ".repeat(60)
    );
    let mut s = spec("rs", &long);
    s.width = 300.;
    same(
        cx,
        s,
        &[
            Step::Fold(0),
            keys(super::code_editor_harness::cmd("down")),
            keys("up up"),
            Step::Fold(0),
        ],
        &[0, 1, 2, 3, 4],
    );
}
