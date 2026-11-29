//! Own UI kit, stage 6d-2b-1, criterion 4: with several cursors Escape collapses them to the primary and stays in
//! the editor (read-only it does neither, as theirs), Left at the text's start and Right at its end stay in it (gpui-component's code editor lets them
//! through only with one caret), and the add-cursor keys work read-only; with one caret Escape reaches the parent.

use super::code_editor_cursor_steps::{Act, add_below, add_key, keys, run_act, step};
use super::code_editor_cursors::same;
use super::code_editor_harness::{Engine, Spec, open, passed, watch};
use super::code_editor_steps::{Step, spec};
use gpui::TestAppContext;

const TEXT: &str = "fn a() {\n    one();\n}\nfn b() {}\n";

/// How many of `pressed` reached the parent after `acts`, in `engine`'s editor.
fn passed_after(
    cx: &mut TestAppContext,
    s: &Spec,
    engine: Engine,
    acts: &[Act],
    pressed: &str,
) -> usize {
    let mut s = s.clone();
    s.engine = engine;
    watch(cx, &[pressed]);
    let (view, vcx) = open(cx, s);
    for a in acts {
        run_act(&view, vcx, a);
    }
    passed(&view, vcx);
    vcx.simulate_keystrokes(pressed);
    vcx.run_until_parked();
    passed(&view, vcx)
}

fn both(cx: &mut TestAppContext, s: &Spec, acts: &[Act], pressed: &str) -> (usize, usize) {
    let ours = passed_after(cx, s, Engine::Ours, acts, pressed);
    let theirs = passed_after(cx, s, Engine::Theirs, acts, pressed);
    crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"))
        .check("theirs", format!("{theirs:?}"));
    (ours, theirs)
}

#[gpui::test]
fn escape_collapses_several_and_passes_one(cx: &mut TestAppContext) {
    for read_only in [false, true] {
        let mut s = spec("rs", TEXT);
        s.read_only = read_only;
        let several = [step(Step::Line(0)), keys("right"), add_below(), add_below()];
        // Read-only, theirs' Escape keeps the cursors and lets the key through.
        let (ours, theirs) = both(cx, &s, &several, "escape");
        assert_eq!(ours, theirs, "several cursors, read-only {read_only}");
        assert_eq!(ours, usize::from(read_only), "read-only {read_only}");
        let (ours, theirs) = both(cx, &s, &[step(Step::Line(0))], "escape");
        assert_eq!(ours, theirs, "one caret, read-only {read_only}");
        let mut steps = several.to_vec();
        steps.extend([keys("escape"), keys("down")]);
        same(cx, &s, &steps);
    }
}

#[gpui::test]
fn left_at_the_start_and_right_at_the_end_stay_with_several(cx: &mut TestAppContext) {
    let s = spec("rs", TEXT);
    let at_start = [step(Step::Line(0)), add_below()];
    assert_eq!(both(cx, &s, &at_start, "left"), (0, 0));
    let at_end = [step(Step::Line(3)), keys("down"), add_key_above()];
    let (ours, theirs) = both(cx, &s, &at_end, "right");
    assert_eq!(ours, theirs);
}

fn add_key_above() -> Act {
    keys(add_key("up"))
}

#[gpui::test]
fn add_keys_work_read_only_and_never_reach_the_parent(cx: &mut TestAppContext) {
    let mut s = spec("rs", TEXT);
    s.read_only = true;
    same(
        cx,
        &s,
        &[
            step(Step::Line(1)),
            keys("right right"),
            add_below(),
            keys("left"),
        ],
    );
    for k in [add_key("down"), add_key("up")] {
        let at = [step(Step::Line(1))];
        let (ours, theirs) = both(cx, &s, &at, &k);
        assert_eq!(ours, theirs, "{k} read-only");
    }
}
