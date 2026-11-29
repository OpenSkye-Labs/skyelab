//! Own UI kit, stage 6d-2a, criteria 3 and 4: our code editor folds brace blocks as gpui-component's code editor did
//! for the file preview. The blocks that fold (braces outside quotes and `//` or `#` comments, at least two lines
//! apart), the gutter spots a press folds or unfolds from (swept 1 px at a time across and down a line's gutter),
//! the lines a fold hides (between its `{` and `}` lines), and where the caret goes on keys around a fold all match
//! theirs. A language syntect doesn't know has nothing to fold.

use super::code_editor_harness::{Engine, Host, box_bounds, open};
use super::code_editor_steps::{Step, keys, line_top, press, same, spec};
use gpui::{Bounds, Entity, Pixels, TestAppContext, VisualTestContext, point, px};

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

type Press = (usize, i32, i32, bool, (usize, usize));

/// A fresh window of `engine` and the presses `at` picks there (line, x, y) from each line's first character box:
/// whether each changed which lines are drawn, and the selection after it (a press that misses the chevron goes to
/// the text as theirs does).
fn presses_in(
    cx: &mut TestAppContext,
    engine: Engine,
    language: &'static str,
    at: impl Fn(usize, Bounds<Pixels>, Bounds<Pixels>) -> Vec<(Pixels, Pixels)>,
) -> Vec<Press> {
    let mut s = spec(language, BLOCKS);
    s.engine = engine;
    let (view, vcx) = open(cx, s);
    let shown = box_bounds(vcx);
    let rows: Vec<_> = (0..LINES)
        .map(|l| {
            let at = super::code_editor_steps::line_start(BLOCKS, l);
            super::code_editor_harness::bounds_of(&view, vcx, at..at + 1)
        })
        .collect();
    let mut out = Vec::new();
    for (line, b) in rows.iter().enumerate() {
        // Only rows wholly in the box: a press on a row cut by its edge scrolls, and that is not what this measures.
        let Some(b) = b.filter(|b| b.bottom() <= shown.bottom()) else {
            continue;
        };
        for (x, y) in at(line, b, shown) {
            let before = tops(&view, vcx);
            press(vcx, point(x, y));
            out.push((
                line,
                f32::from(x - shown.left()) as i32,
                f32::from(y - shown.top()) as i32,
                tops(&view, vcx) != before,
                super::code_editor_harness::selection(&view, vcx),
            ));
        }
    }
    out
}

/// Presses across every line's gutter (1 px apart, at the row's middle), then down lines 0 and 3 (1 px apart, from
/// 4 px above the row to 4 px below it, at three x's, a fresh window for each).
fn presses(cx: &mut TestAppContext, engine: Engine, language: &'static str) -> Vec<Press> {
    let mut out = presses_in(cx, engine, language, |_, b, shown| {
        let mut v = Vec::new();
        let mut x = shown.left() + px(1.);
        while x < b.left() {
            v.push((x, b.center().y));
            x += px(1.);
        }
        v
    });
    for line in [0, 3] {
        for dx in [16., 10., 4.] {
            out.extend(presses_in(cx, engine, language, |l, b, _| {
                let mut v = Vec::new();
                let mut y = b.top() - px(4.);
                while l == line && y < b.bottom() + px(4.) {
                    v.push((b.left() - px(dx), y));
                    y += px(1.);
                }
                v
            }));
        }
    }
    out
}

#[gpui::test]
fn chevron_presses_match(cx: &mut TestAppContext) {
    for language in ["rs", "txt", ""] {
        let theirs = presses(cx, Engine::Theirs, language);
        crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"))
            .check("theirs", format!("{theirs:?}"));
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
    // Clicks and drags below and between folds land on the line drawn there.
    steps.extend([
        Step::Click(7, 5),
        Step::Click(8, 0),
        Step::Click(16, 0),
        Step::Drag((2, 3), (7, 6)),
        Step::Drag((16, 0), (12, 4)),
    ]);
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
            keys(super::text_area_harness::to_end()),
            keys("up up"),
            Step::Fold(0),
        ],
        &[0, 1, 2, 3, 4],
    );
}
