//! An edit and a caret step in one frame: the step must not read the last frame's fold map.

use super::code_editor_harness::{open, ours};
use super::code_editor_steps::{Step, keys, run_step, spec};
use gpui::{EntityInputHandler as _, TestAppContext};

const TEXT: &str = "x\na {\n b\n c\n}\n";

#[gpui::test]
fn a_step_right_after_an_edit_in_the_same_frame_moves_one_character(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, spec("rs", TEXT));
    run_step(&view, vcx, &Step::Fold(1));
    run_step(&view, vcx, &Step::Line(0));
    run_step(&view, vcx, &keys("end"));
    let input = ours(&view, vcx);
    let (head, next) = vcx.update(|window, cx| {
        input.update(cx, |i, cx| {
            i.replace_text_in_range(None, "zzzzzz", window, cx);
            let head = i.buffer.head();
            (head, i.next_char(head))
        })
    });
    assert_eq!(next, head + 1, "stale fold map");
}
