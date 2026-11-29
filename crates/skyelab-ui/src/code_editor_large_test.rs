//! Own UI kit, stage 6d-1, criteria 6 and 11: large files. Our code editor builds only the rows in view (plus a page
//! each way). A file over the synchronous parse limit is colored by the background parse, a block comment opened on
//! the first line reaching line 9,000, and an edit keeps the colors of lines it didn't touch until that parse catches
//! up. The speed comparison with gpui-component's editor needs real fonts: `code_editor_real_text_test.rs`.

use super::code_editor_harness::{Engine, Spec, code_lines, go_to_line, open, ours as our_input};
use gpui::{TestAppContext, VisualTestContext};
use std::time::Duration;

#[gpui::test]
fn only_the_rows_in_view_are_built(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, &code_lines(10_000)));
    let input = our_input(&view, vcx);
    let built = |vcx: &mut VisualTestContext| input.read_with(vcx, |i, _| i.drawn_lines());
    // 320 px at 19.5 px a row shows 16 rows; a page above and below at most.
    assert!(built(vcx).len() <= 16 * 3 + 2, "{:?}", built(vcx));
    go_to_line(&view, vcx, 7000);
    let lines = built(vcx);
    assert!(
        lines.contains(&7000) && lines.len() <= 16 * 3 + 2,
        "{lines:?}"
    );
}

#[gpui::test]
fn a_big_file_is_colored_by_the_background_parse(cx: &mut TestAppContext) {
    // Over the 64 KiB synchronous limit; a block comment opened on line 0 and closed on line 9,500.
    let mut lines: Vec<String> = code_lines(10_000).lines().map(str::to_owned).collect();
    lines[0] = "/* opened".into();
    lines[9_500] = "closed */".into();
    let text = lines.join("\n");
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, &text));
    let input = our_input(&view, vcx);
    go_to_line(&view, vcx, 9_000);
    vcx.executor().advance_clock(Duration::from_millis(500));
    vcx.run_until_parked();
    let names = |vcx: &mut VisualTestContext, line: usize| {
        input.read_with(vcx, |i, _| {
            i.painted_spans(line)
                .into_iter()
                .map(|(_, n)| n)
                .collect::<Vec<_>>()
        })
    };
    let inside = names(vcx, 9_000);
    assert!(
        !inside.is_empty() && inside.iter().all(|n| *n == "comment"),
        "inside the block comment: {inside:?}"
    );
    assert!(names(vcx, 9_601).contains(&"keyword"), "after it");
    // A keystroke on line 9,000 keeps line 9,601's colors before the next parse.
    vcx.simulate_keystrokes("x");
    vcx.run_until_parked();
    assert!(names(vcx, 9_601).contains(&"keyword"));
}
