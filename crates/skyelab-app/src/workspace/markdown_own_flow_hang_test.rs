//! A chip whose text starts with closing punctuation and a space, at a break, followed by CJK text.

use super::markdown_draw_test::{show, window};
use gpui::TestAppContext;

#[gpui::test]
fn a_hung_chip_start_keeps_lines_on_char_boundaries(cx: &mut TestAppContext) {
    let src = "aa `; ls` 一二三四五六七八九十一二三四五六七八九十一二三四五六七八九十一二三四五六七八九十\n";
    let (view, cx) = window(cx, "", false, 640.);
    for w in 24..=200 {
        view.update(cx, |v, cx| {
            v.width = gpui::px(w as f32);
            cx.notify();
        });
        show(&view, src, true, cx);
    }
}
