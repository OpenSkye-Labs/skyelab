//! Acceptance (#46): replacing a code editor's text because the file changed on disk (`reload_value`) keeps the
//! caret's line and column and the view where it was; `set_value` sends both to the start.

use super::code_editor_harness::{Engine, Spec, bounds_of, code_lines, go_to_line, open, ours};
use gpui::TestAppContext;

#[gpui::test]
fn a_reload_keeps_the_caret_and_the_view(cx: &mut TestAppContext) {
    let text = code_lines(400);
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, &text));
    go_to_line(&view, vcx, 300);
    let at = |t: &str| t.split('\n').take(300).map(|l| l.len() + 1).sum::<usize>();
    let before = bounds_of(&view, vcx, at(&text)..at(&text) + 1).expect("line 300 drawn");
    // Line 0 changes; line 300 stays where it was in the text.
    let new = text.replacen("fn f0(", "fn g0(", 1);
    let input = ours(&view, vcx);
    vcx.update(|window, cx| input.update(cx, |i, cx| i.reload_value(&new, window, cx)));
    vcx.run_until_parked();
    assert_eq!(input.read_with(vcx, |i, _| i.value().to_string()), new);
    assert_eq!(
        input.read_with(vcx, |i, _| i.cursor_position()),
        (300, 0),
        "CARET_MOVED"
    );
    let after = bounds_of(&view, vcx, at(&new)..at(&new) + 1).expect("line 300 still drawn");
    assert_eq!(after.top(), before.top(), "VIEW_JUMPED: the reload scrolled the view");
}

#[gpui::test]
fn a_shorter_reload_holds_the_caret_to_the_text(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, &code_lines(400)));
    go_to_line(&view, vcx, 300);
    let input = ours(&view, vcx);
    vcx.update(|window, cx| input.update(cx, |i, cx| i.reload_value("a\nbb\n", window, cx)));
    vcx.run_until_parked();
    assert_eq!(input.read_with(vcx, |i, _| i.cursor_position()), (2, 0));
}
