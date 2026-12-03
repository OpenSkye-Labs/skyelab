//! #248.4: the image viewer is named after its image, not "Dialog".

use super::image_viewer;
use super::palette_test::{open, setup};
use super::threads_test::test_backend;
use gpui::{Image, ImageFormat, TestAppContext};
use std::sync::Arc;

#[gpui::test]
fn the_viewer_is_named_after_the_image(cx: &mut TestAppContext) {
    setup(cx);
    let (_ws, cx) = open(test_backend(), cx);
    let image = Arc::new(Image::from_bytes(ImageFormat::Png, Vec::new()));
    cx.update(|window, cx| image_viewer::open(image, "pasted-1.png".into(), window, cx));
    cx.run_until_parked();
    assert_eq!(crate::ui::test_support::dialogs(cx), ["Image: pasted-1.png"]);
}
