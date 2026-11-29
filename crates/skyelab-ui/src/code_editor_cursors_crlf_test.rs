//! Own UI kit, stage 6d-2b-1, review proof: a column block past a short CRLF line keeps its width (its columns past
//! the line's end count, as on an LF line).

use super::code_editor_cursor_steps::{drag, run_act};
use super::code_editor_harness::{Engine, open, ours};
use super::code_editor_steps::spec;
use gpui::TestAppContext;

fn block(cx: &mut TestAppContext, text: &str) -> Vec<(usize, usize)> {
    let mut s = spec("rs", text);
    s.engine = Engine::Ours;
    let (view, vcx) = open(cx, s);
    // From column 2 of a long line to 6 columns along a 2-character line below it.
    run_act(&view, vcx, &drag("alt-shift", (0, 2), (1, 6)));
    ours(&view, vcx).read_with(vcx, |i, _| i.selections())
}

#[gpui::test]
fn a_column_block_past_a_short_crlf_line_keeps_its_width(cx: &mut TestAppContext) {
    let lf = block(cx, "abcdefgh\nab\nabcdefgh\n");
    assert_ne!(lf[0].0, lf[0].1, "LF control: {lf:?}");
    let crlf = block(cx, "abcdefgh\r\nab\r\nabcdefgh\r\n");
    assert_ne!(
        crlf[0].0, crlf[0].1,
        "CRLF block narrowed to the short row: {crlf:?}"
    );
}
