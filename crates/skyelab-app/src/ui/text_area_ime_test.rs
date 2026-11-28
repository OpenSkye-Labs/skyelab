//! Own UI kit, stage 6b, criterion 7: the input method works on any line of a multi-line field: UTF-16 ranges
//! convert as on one line, and the places it asks for (its window, a click) are on the right row.

use super::text_area_harness::{Engine, Spec, bounds_of, open, ours};
use gpui::{EntityInputHandler as _, TestAppContext, point, px};

#[gpui::test]
fn composing_on_the_second_line(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, "ab\n😀"));
    let input = ours(&view, vcx);
    // "ab\n😀" is 5 UTF-16 units; compose "ni" then "你" after it.
    vcx.update(|window, cx| {
        input.update(cx, |i, cx| {
            i.replace_and_mark_text_in_range(None, "ni", None, window, cx);
            assert_eq!(i.marked_text_range(window, cx), Some(5..7));
            i.replace_and_mark_text_in_range(Some(5..7), "你", None, window, cx);
            assert_eq!(i.marked_text_range(window, cx), Some(5..6));
            let mut adjusted = None;
            assert_eq!(
                i.text_for_range(3..6, &mut adjusted, window, cx).as_deref(),
                Some("😀你")
            );
            let sel = i
                .selected_text_range(false, window, cx)
                .expect("a selection");
            assert_eq!(sel.range, 6..6);
        })
    });
    vcx.run_until_parked();
    let first = bounds_of(&view, vcx, 0..1);
    let marked = bounds_of(&view, vcx, 5..6);
    assert_eq!(
        marked.top(),
        first.top() + first.size.height,
        "the composition is on the second row"
    );
}

#[gpui::test]
fn a_point_on_the_third_row_names_its_character(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, "one\ntwo\nthree"));
    let input = ours(&view, vcx);
    let t = bounds_of(&view, vcx, 8..9);
    let at =
        super::text_area_harness::window_point(&view, vcx, point(t.left() + px(1.), t.center().y));
    let whole = super::text_area_harness::box_bounds(vcx);
    let index = vcx
        .update(|window, cx| input.update(cx, |i, cx| i.character_index_for_point(at, window, cx)));
    assert_eq!(index, Some(8), "inside {whole:?}");
}
