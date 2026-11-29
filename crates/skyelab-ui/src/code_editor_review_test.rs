//! Own UI kit, stage 6d-1, review findings: each test is the input a reviewer found to break the code editor.

use super::code_editor_harness::{
    Engine, Spec, box_bounds, cmd, code_lines, open, ours, selection, value,
};
use super::text_area_harness::redo;
use gpui::{
    EntityInputHandler as _, Modifiers, ScrollDelta, ScrollEvent, ScrollSource, TestAppContext,
    TouchPhase, VisualTestContext, point,
};

fn wheel_down(vcx: &mut VisualTestContext, lines: f32) {
    let center = box_bounds(vcx).center();
    vcx.simulate_event(ScrollEvent {
        position: center,
        delta: ScrollDelta::Lines(point(0., -lines)),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
        source: ScrollSource::Pointer,
    });
    vcx.run_until_parked();
}

#[gpui::test]
fn indenting_a_whole_file_near_2_mib_keeps_all_of_it(cx: &mut TestAppContext) {
    let text = "a\n".repeat(700_000);
    let mut spec = Spec::new(Engine::Ours, &text);
    spec.language = "";
    let (view, vcx) = open(cx, spec);
    vcx.simulate_keystrokes(&format!("{} {}", cmd("a"), cmd("]")));
    vcx.run_until_parked();
    let after = value(&view, vcx);
    assert_eq!(
        after.len(),
        text.len() + 2 * 700_001,
        "indent truncated the file"
    );
}

#[gpui::test]
fn down_after_scrolling_the_caret_away_moves_from_the_caret(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, &code_lines(10_000)));
    let input = ours(&view, vcx);
    for _ in 0..5 {
        wheel_down(vcx, 40.);
    }
    assert!(
        input.read_with(vcx, |i, _| i.drawn_lines().start) > 50,
        "the wheel scrolled"
    );
    vcx.simulate_keystrokes("down");
    vcx.run_until_parked();
    let line = input.read_with(vcx, |i, _| i.cursor_line());
    assert_eq!(line, 1, "Down from line 0 went to line {line}");
}

#[gpui::test]
fn home_after_scrolling_the_caret_away_stays_on_its_line(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, &code_lines(10_000)));
    let input = ours(&view, vcx);
    vcx.simulate_keystrokes("right right right");
    for _ in 0..5 {
        wheel_down(vcx, 40.);
    }
    vcx.simulate_keystrokes("home");
    vcx.run_until_parked();
    let at = input.read_with(vcx, |i, _| i.cursor());
    assert_eq!(at, 0, "Home from line 0 went to offset {at}");
}

#[gpui::test]
fn redo_of_a_block_indent_keeps_the_selection(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, "a\nb\n"));
    vcx.simulate_keystrokes("shift-down tab");
    vcx.run_until_parked();
    let indented = selection(&view, vcx);
    vcx.simulate_keystrokes(&format!("{} {}", cmd("z"), redo()));
    vcx.run_until_parked();
    assert_eq!(selection(&view, vcx), indented, "redo lost the selection");
}

#[gpui::test]
fn shift_enter_keeps_the_indent(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, "    foo"));
    vcx.simulate_keystrokes("end shift-enter x");
    vcx.run_until_parked();
    assert_eq!(
        value(&view, vcx),
        "    foo\n    x",
        "shift-enter dropped the indent"
    );
}

#[gpui::test]
fn a_text_area_answers_the_input_method_right_after_typing(cx: &mut TestAppContext) {
    use super::text_area_harness as area;
    let (view, vcx) = area::open(cx, area::Spec::new(area::Engine::Ours, "abc"));
    let input = area::ours(&view, vcx);
    let answer = vcx.update(|window, cx| {
        input.update(cx, |i, cx| {
            i.replace_text_in_range(None, "d", window, cx);
            i.bounds_for_range(4..4, gpui::Bounds::default(), window, cx)
        })
    });
    assert!(
        answer.is_some(),
        "no box for the caret before the next frame"
    );
}
