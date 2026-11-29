//! An inline `<img>` with an explicit width and height, inside a markdown paragraph among text, takes that size on
//! ours as on the engine: the text after it and the paragraph below land in the same place.

use super::markdown_draw_test::{assert_same, every_char, frame, mark, rendered, show, tint, window};
use gpui::TestAppContext;

const SRC: &str = "Before <img src=\"nowhere.png\" width=\"40\" height=\"20\"> after the image.\n\nBelow it.\n";

#[gpui::test]
fn an_inline_img_with_a_size_takes_it(cx: &mut TestAppContext) {
    let (view, cx) = window(cx, "", false, 640.);
    show(&view, SRC, cx);
    let text = rendered(&view, cx);
    mark(&view, &every_char(&text), tint, cx);
    let painted = frame(cx);
    super::markdown_draw_test::freeze("sized img: rendered text", &text);
    assert_same("sized img (light, 640 px)", &painted);
    super::markdown_draw_test::finish_frozen();
}
