//! #248.1: an image chip in the composer shows the image and opens the viewer; the chip is named after it.

use gpui::{Modifiers, TestAppContext};

pub(super) fn names(cx: &mut gpui::VisualTestContext) -> Vec<String> {
    crate::ui::test_support::tree(cx)
        .iter()
        .filter_map(|s| s.label().map(str::to_owned))
        .collect()
}

pub(super) fn composer_with(
    files: Vec<skyelab_agent::Attachment>,
    cx: &mut TestAppContext,
) -> (super::claude_folded_turns_test::One, &mut gpui::VisualTestContext) {
    let bin = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = super::claude_folded_turns_test::one_view(cx, skyelab_core::Provider::Claude, bin, None);
    one.view.update(cx, |v, cx| {
        v.composer.attachments = files;
        cx.notify();
    });
    cx.run_until_parked();
    (one, cx)
}

#[gpui::test]
fn an_image_chip_shows_the_image_and_opens_the_viewer(cx: &mut TestAppContext) {
    let png = crate::ui::image_bombs::real(image::ImageFormat::Png, 8);
    let file = skyelab_agent::Attachment::new("pasted-1.png", png).expect("a PNG");
    let (_one, cx) = composer_with(vec![file], cx);
    let thumb = cx
        .debug_bounds("composer-image-thumb")
        .expect("NO_THUMB: the chip draws no thumbnail of the image");
    let names = names(cx);
    assert!(
        names.iter().any(|n| n == "Open image pasted-1.png"),
        "CHIP_UNNAMED: no chip named after the image: {names:?}"
    );
    cx.simulate_click(thumb.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(
        cx.update(crate::ui::has_active_dialog),
        "NO_VIEWER: clicking the thumbnail opened nothing"
    );
}

#[gpui::test]
fn many_images_scroll_in_a_tray_two_rows_tall(cx: &mut TestAppContext) {
    let png = crate::ui::image_bombs::real(image::ImageFormat::Png, 8);
    let files = (0..40)
        .map(|i| skyelab_agent::Attachment::new(format!("{i}.png"), png.clone()).expect("a PNG"))
        .collect();
    let (_one, cx) = composer_with(files, cx);
    let tray = cx.debug_bounds("composer-attachments").expect("the tray");
    assert!(
        tray.size.height <= gpui::px(160.),
        "TRAY_UNBOUNDED: 40 images grow the tray to {:?}, pushing the prompt away",
        tray.size.height
    );
    // At the smallest window the app opens, Send stays on screen below the tray.
    cx.simulate_resize(gpui::size(gpui::px(800.), gpui::px(560.)));
    cx.run_until_parked();
    let send = cx.update(|window, _| {
        crate::ui::test_support::snapshots(window)
            .into_iter()
            .find(|s| s.label().is_some_and(|l| l.starts_with("Send")) && s.visible())
            .map(|s| (s.bounds(), window.viewport_size()))
    });
    let (send, viewport) = send.expect("SEND_HIDDEN: no visible Send under 40 images");
    assert!(send.bottom() <= viewport.height, "SEND_OFFSCREEN: {send:?} past {viewport:?}");
}
