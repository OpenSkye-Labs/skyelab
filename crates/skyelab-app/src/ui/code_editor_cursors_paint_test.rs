//! Own UI kit, stage 6d-2b-1, criterion 7: with several cursors in view every caret is painted where
//! gpui-component's code editor paints it, and the active line fill only on the primary's line (ours alone: theirs
//! paints it only with a theme color the test theme leaves out). Each selection's
//! fill is painted over its own range (our recorded fills against our own range bounds; theirs paints paths a test
//! can't read, so the fills' look is the live Gallery check's).

use super::code_editor_cursor_steps::{Act, add_below, drag, keys, run_act, step};
use super::code_editor_harness::{Engine, Host, open, ours};
use super::code_editor_steps::{Step, spec};
use gpui::{Entity, TestAppContext, VisualTestContext};

const TEXT: &str = "fn alpha() {\n    let b = 2;\n    let c = 3;\n}\n";

/// Painted quads as (x, y, width, height) in window pixels, rounded to 1/10 px: the 1 px carets and the fills
/// as wide as the editor's text area (the active line).
fn quads(vcx: &mut VisualTestContext) -> (Vec<[i32; 4]>, Vec<[i32; 4]>) {
    let (quads, scale) = vcx.update(|w, _| (w.painted_quads(), w.scale_factor()));
    let r = |p: gpui::ScaledPixels| (p.0 / scale * 10.).round() as i32;
    let all: Vec<[i32; 4]> = quads
        .iter()
        .map(|q| q.bounds)
        .map(|b| {
            [
                r(b.origin.x),
                r(b.origin.y),
                r(b.size.width),
                r(b.size.height),
            ]
        })
        .collect();
    // Carets are 1 px wide and shorter than a row (indent guides span whole rows).
    let carets = all
        .iter()
        .copied()
        .filter(|q| q[2] <= 15 && q[3] >= 80 && q[3] < 180)
        .collect();
    let lines = all
        .iter()
        .copied()
        .filter(|q| q[2] >= 3000 && q[3] < 300)
        .collect();
    (carets, lines)
}

fn painted(
    cx: &mut TestAppContext,
    engine: Engine,
    acts: &[Act],
) -> (Vec<[i32; 4]>, Vec<[i32; 4]>) {
    let mut s = spec("rs", TEXT);
    s.engine = engine;
    let (view, vcx) = open(cx, s);
    for a in acts {
        run_act(&view, vcx, a);
    }
    let _: &Entity<Host> = &view;
    quads(vcx)
}

fn cases() -> Vec<Vec<Act>> {
    vec![
        vec![
            step(Step::Line(0)),
            keys("right right"),
            add_below(),
            add_below(),
        ],
        vec![
            step(Step::Line(1)),
            keys("end"),
            add_below(),
            keys("shift-left shift-left"),
        ],
        vec![drag("alt-shift", (1, 4), (2, 9))],
    ]
}

#[gpui::test]
fn every_caret_and_one_active_line_are_painted_as_theirs(cx: &mut TestAppContext) {
    for acts in cases() {
        let o = painted(cx, Engine::Ours, &acts);
        let t = painted(cx, Engine::Theirs, &acts);
        assert_eq!(o.0, t.0, "carets after {acts:?}");
        // Theirs paints its active line only with a theme color the test theme leaves out: ours must paint one,
        // on the primary's row (the first caret listed is the primary's, painted first).
        assert_eq!(o.1.len(), 1, "one active line after {acts:?}: {:?}", o.1);
        let primary = o.0.first().expect("a caret");
        assert!(
            o.1[0][1] <= primary[1] && primary[1] < o.1[0][1] + o.1[0][3],
            "the active line holds the primary's caret after {acts:?}"
        );
        assert!(o.0.len() >= 2, "several carets after {acts:?}: {:?}", o.0);
    }
}

#[gpui::test]
fn each_selection_is_filled_over_its_own_range(cx: &mut TestAppContext) {
    for acts in cases() {
        let mut s = spec("rs", TEXT);
        s.engine = Engine::Ours;
        let (view, vcx) = open(cx, s);
        for a in &acts {
            run_act(&view, vcx, a);
        }
        let input = ours(&view, vcx);
        let (fills, want) = input.read_with(vcx, |i, _| {
            let want: Vec<_> = i
                .selections()
                .iter()
                .filter(|(a, h)| a != h)
                // The first character of each: a multi-row selection's whole box would cover the gaps between rows.
                .filter_map(|&(a, h)| i.range_bounds(a.min(h)..a.min(h) + 1))
                .collect();
            (i.painted_selection_fills(), want)
        });
        assert_eq!(
            fills.len(),
            want.len(),
            "one fill per selection after {acts:?}"
        );
        for b in want {
            assert!(
                fills.iter().any(|f| f.contains(&b.center())),
                "a fill over {b:?} after {acts:?}: {fills:?}"
            );
        }
    }
}
