//! The input method's box right after an edit above a fold: the last frame's line map is all that is known then, and
//! a caret that moved past where that frame had hidden lines is still on a drawn line.

use super::code_editor_fold_test::BLOCKS;
use super::code_editor_harness::{open, ours};
use super::code_editor_steps::{Step, keys, run_step, spec};
use gpui::{Bounds, EntityInputHandler as _, TestAppContext, point, px, size};

#[gpui::test]
fn a_composition_above_a_fold_keeps_its_box(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, spec("rs", BLOCKS));
    run_step(&view, vcx, &Step::Fold(3));
    run_step(&view, vcx, &Step::Line(2));
    run_step(&view, vcx, &keys("end"));
    let input = ours(&view, vcx);
    let any = Bounds::new(point(px(0.), px(0.)), size(px(480.), px(320.)));
    let (caret, boxed) = vcx.update(|window, cx| {
        input.update(cx, |i, cx| {
            i.replace_and_mark_text_in_range(None, "日本語です", None, window, cx);
            let marked = i.marked_text_range(window, cx).expect("a composition");
            let caret = marked.end..marked.end;
            let boxed = i.bounds_for_range(caret.clone(), any, window, cx);
            (caret, boxed)
        })
    });
    assert!(
        boxed.is_some(),
        "the input method gets no box for the caret at utf16 {caret:?} on line 2, right after the edit"
    );
}
