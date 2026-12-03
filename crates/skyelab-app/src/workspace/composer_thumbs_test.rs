//! #248 review: the composer's thumbnail cache serves the same image attached twice from one decode, and lets go of
//! the images once the composer has none.

use gpui::TestAppContext;
use std::sync::Arc;

fn thumbs(
    one: &super::claude_folded_turns_test::One,
    cx: &mut gpui::VisualTestContext,
) -> Vec<Arc<gpui::Image>> {
    one.view.read_with(cx, |v, _| v.composer.thumbs.held())
}

#[gpui::test]
fn one_decode_per_image_and_none_kept_once_empty(cx: &mut TestAppContext) {
    let png = crate::ui::image_bombs::real(image::ImageFormat::Png, 8);
    let file = skyelab_agent::Attachment::new("a.png", png).expect("a PNG");
    let (one, cx) = super::composer_image_chip_test::composer_with(vec![file.clone(), file], cx);
    let first = thumbs(&one, cx);
    one.view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    let again = thumbs(&one, cx);
    assert_eq!(first.len(), 1, "REDECODED: the same image twice makes {} images", first.len());
    assert!(Arc::ptr_eq(&first[0], &again[0]), "REDECODED: a redraw made the image again");
    one.view.update(cx, |v, cx| {
        v.composer.attachments.clear();
        cx.notify();
    });
    cx.run_until_parked();
    assert!(thumbs(&one, cx).is_empty(), "KEPT: the cache holds images after the composer emptied");
}
