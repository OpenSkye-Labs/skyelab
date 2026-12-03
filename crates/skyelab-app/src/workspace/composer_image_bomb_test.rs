//! #248.1: an image over the decode limits never reaches GPUI from the composer: its chip says why instead.

use crate::ui::image_bombs as bombs;
use gpui::TestAppContext;

#[gpui::test]
fn a_bomb_chip_shows_the_placeholder_and_no_image(cx: &mut TestAppContext) {
    let bomb = skyelab_agent::Attachment::new("bomb.png", bombs::png(100_000, 100_000)).expect("a PNG");
    let (_one, cx) = super::composer_image_chip_test::composer_with(vec![bomb], cx);
    assert!(
        cx.debug_bounds("composer-image-refused").is_some(),
        "NO_PLACEHOLDER: the bomb's chip doesn't say it can't be previewed"
    );
    assert!(
        cx.debug_bounds("composer-image-thumb").is_none(),
        "DECODED: the bomb was handed to GPUI as an image"
    );
    let names = super::composer_image_chip_test::names(cx);
    assert!(
        names.iter().any(|n| n == "Image bomb.png, too large to preview"),
        "{names:?}"
    );
}
