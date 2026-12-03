//! #251 item 2: a `file:line` link opened the file with that line as the last, half-cut line in view and nothing to
//! show which one was meant. `TextInput::jump_to_line` puts the line about a third of the way down the editor and
//! highlights it briefly, the highlight ending on the executor clock.

use super::code_editor_harness::{Engine, Spec, box_bounds, bounds_of, code_lines, open, ours};
use gpui::{TestAppContext, px};
use std::time::Duration;

#[gpui::test]
fn a_jump_lands_the_line_a_third_down_and_flashes_it(cx: &mut TestAppContext) {
    let text = code_lines(200);
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, &text));
    let line = 60;
    let input = ours(&view, vcx);
    vcx.update(|window, cx| input.update(cx, |i, cx| i.jump_to_line(line, window, cx)));
    vcx.run_until_parked();
    let editor = box_bounds(vcx);
    let start: usize = text.split('\n').take(line).map(|l| l.len() + 1).sum();
    let row = bounds_of(&view, vcx, start..start + 1).expect("the line is drawn");
    let third = editor.top() + editor.size.height / 3.;
    assert!(
        (row.top() - third).abs() <= row.size.height,
        "line {line} at y {:?}, want about a third down ({third:?}) of {editor:?}",
        row.top()
    );
    assert_eq!(input.read_with(vcx, |i, _| i.flashed_line()), Some(line), "the line is highlighted");
    let (band, color) = input.read_with(vcx, |i, _| i.flash_band()).expect("NOT_PAINTED: no band drawn");
    // At the theme's own selection strength (0.2, then 0.45 of it) the live check saw no band at all.
    assert!(color.a >= 0.3, "FAINT: a band you can see: {color:?}");
    assert!((band.top() - row.top()).abs() < px(1.), "the band is on the line: {band:?} vs {row:?}");

    vcx.executor().advance_clock(Duration::from_millis(1000));
    vcx.run_until_parked();
    assert_eq!(input.read_with(vcx, |i, _| i.flashed_line()), Some(line), "still lit after a second");
    vcx.executor().advance_clock(Duration::from_millis(600));
    vcx.run_until_parked();
    assert_eq!(input.read_with(vcx, |i, _| i.flashed_line()), None, "the highlight ends after 1.5 s");
}

#[gpui::test]
fn a_jump_near_the_top_does_not_scroll_past_it(cx: &mut TestAppContext) {
    let text = code_lines(200);
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, &text));
    let input = ours(&view, vcx);
    vcx.update(|window, cx| input.update(cx, |i, cx| i.jump_to_line(1, window, cx)));
    vcx.run_until_parked();
    let editor = box_bounds(vcx);
    let first = bounds_of(&view, vcx, 0..1).expect("the first line is drawn");
    assert!(first.top() >= editor.top(), "the first line stays in view: {first:?} in {editor:?}");
}

#[gpui::test]
fn a_new_text_drops_the_old_highlight(cx: &mut TestAppContext) {
    let text = code_lines(200);
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, &text));
    let input = ours(&view, vcx);
    vcx.update(|window, cx| input.update(cx, |i, cx| i.jump_to_line(60, window, cx)));
    vcx.update(|window, cx| input.update(cx, |i, cx| i.set_value("fn other() {}", window, cx)));
    vcx.run_until_parked();
    assert_eq!(input.read_with(vcx, |i, _| i.flashed_line()), None, "another file shows no stale highlight");
}

#[gpui::test]
fn a_jump_into_a_fold_opens_it(cx: &mut TestAppContext) {
    let text = code_lines(200);
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, &text));
    let input = ours(&view, vcx);
    // code_lines: line 60 opens `fn f60 {`, lines 61-62 are its body.
    vcx.update(|_, cx| input.update(cx, |i, cx| i.toggle_fold(60, cx)));
    vcx.run_until_parked();
    vcx.update(|window, cx| input.update(cx, |i, cx| i.jump_to_line(61, window, cx)));
    vcx.run_until_parked();
    let editor = box_bounds(vcx);
    let start: usize = text.split('\n').take(61).map(|l| l.len() + 1).sum();
    let row = bounds_of(&view, vcx, start + 4..start + 5).expect("the line is drawn");
    let header: usize = text.split('\n').take(60).map(|l| l.len() + 1).sum();
    let above = bounds_of(&view, vcx, header..header + 1).expect("the header is drawn");
    assert!(row.top() > above.top() && row.top() < editor.bottom(), "line 61 shows below its header: {row:?}");
    assert_eq!(input.read_with(vcx, |i, _| i.cursor_line()), 61, "the caret is on the line asked for");
}
