//! The shared image gate refuses decompression bombs from their headers: quickly, and without allocating what the
//! header declares (dhat measures the heap; nextest runs each test in its own process, so one profiler at a time).

use gpui::ImageFormat as F;
use skyelab_ui::image_bombs as bombs;
use skyelab_ui::image_limits::{self, Refused};
use std::time::{Duration, Instant};

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

const HEAP: usize = 8 << 20;
const TIME: Duration = Duration::from_secs(1);

/// `check(format, bytes)` under a dhat profiler: its result, wall time and peak heap.
fn measured_check(format: F, bytes: &[u8]) -> (Result<(u32, u32), Refused>, Duration, usize) {
    let _profiler = dhat::Profiler::builder().testing().build();
    let start = Instant::now();
    let out = image_limits::check(format, bytes);
    (out, start.elapsed(), dhat::HeapStats::get().max_bytes)
}

fn assert_refused_quickly(format: F, bytes: &[u8]) -> Refused {
    let (out, took, heap) = measured_check(format, bytes);
    let refused = out.expect_err("a bomb is refused");
    assert!(took < TIME, "{format:?} refusal took {took:?}");
    assert!(heap < HEAP, "{format:?} refusal peaked at {heap} bytes");
    refused
}

#[test]
fn png_declaring_100000_square_is_refused_as_too_large() {
    let refused = assert_refused_quickly(F::Png, &bombs::png(100_000, 100_000));
    assert!(matches!(refused, Refused::TooLarge(_)), "{refused:?}");
}

#[test]
fn png_under_the_side_cap_but_over_the_alloc_cap_is_refused() {
    // 12000×10000 RGBA is 480 MB: under image's own 512 MB default, over ours.
    let refused = assert_refused_quickly(F::Png, &bombs::png(12_000, 10_000));
    assert!(matches!(refused, Refused::TooLarge(_)), "{refused:?}");
}

#[test]
fn jpeg_declaring_its_largest_is_refused_as_too_large() {
    let refused = assert_refused_quickly(F::Jpeg, &bombs::jpeg(65_535, 65_535));
    assert!(matches!(refused, Refused::TooLarge(_)), "{refused:?}");
}

#[test]
fn gif_declaring_its_largest_is_refused_as_too_large() {
    let refused = assert_refused_quickly(F::Gif, &bombs::gif(65_535, 65_535, 1));
    assert!(matches!(refused, Refused::TooLarge(_)), "{refused:?}");
}

#[test]
fn webp_declaring_100000_square_is_refused() {
    assert_refused_quickly(F::Webp, &bombs::webp(100_000, 100_000, 0));
}

#[test]
fn bmp_declaring_100000_square_is_refused() {
    assert_refused_quickly(F::Bmp, &bombs::bmp(100_000, 100_000));
}

#[test]
fn tiff_declaring_100000_square_is_refused() {
    assert_refused_quickly(F::Tiff, &bombs::tiff(100_000));
}

#[test]
fn gif_with_thousands_of_full_canvas_frames_is_refused() {
    // ~105 KB declaring 5000 frames of 1000×1000: 20 GB once every frame is decoded at canvas size.
    let bomb = bombs::gif(1000, 1000, 5000);
    assert!(bomb.len() < 128 << 10, "a small file: {} bytes", bomb.len());
    let refused = assert_refused_quickly(F::Gif, &bomb);
    assert!(matches!(refused, Refused::TooLarge(_)), "{refused:?}");
}

#[test]
fn animated_webp_whose_frames_pass_the_budget_is_refused() {
    // 500 frames of a 1000×1000 canvas: 2 GB decoded.
    let refused = assert_refused_quickly(F::Webp, &bombs::webp(1000, 1000, 500));
    assert!(matches!(refused, Refused::TooLarge(_)), "{refused:?}");
}

#[test]
fn a_few_gif_frames_pass() {
    assert_eq!(
        image_limits::check(F::Gif, &bombs::gif(64, 64, 3)),
        Ok((64, 64))
    );
}

#[test]
fn real_small_images_pass() {
    for (gpui_format, format) in [
        (F::Png, image::ImageFormat::Png),
        (F::Jpeg, image::ImageFormat::Jpeg),
        (F::Gif, image::ImageFormat::Gif),
        (F::Webp, image::ImageFormat::WebP),
        (F::Bmp, image::ImageFormat::Bmp),
        (F::Tiff, image::ImageFormat::Tiff),
    ] {
        let bytes = bombs::real(format, 64);
        assert_eq!(
            image_limits::check(gpui_format, &bytes),
            Ok((64, 64)),
            "{format:?}"
        );
        assert!(
            image_limits::image(gpui_format, bytes).is_ok(),
            "{format:?}"
        );
    }
}

#[test]
fn bytes_it_cannot_measure_are_refused() {
    // Truncated: the PNG signature alone.
    assert_eq!(
        image_limits::check(F::Png, b"\x89PNG\r\n\x1a\n"),
        Err(Refused::Unreadable)
    );
    // Declared as one format, holding another: GPUI decodes by the declared one.
    assert_eq!(
        image_limits::check(F::Jpeg, &bombs::real(image::ImageFormat::Png, 8)),
        Err(Refused::Unreadable)
    );
    // Formats the gate has no reader for.
    assert_eq!(
        image_limits::check(F::Ico, &[0, 0, 1, 0, 1, 0]),
        Err(Refused::Unreadable)
    );
    assert_eq!(
        image_limits::check(F::Pnm, b"P6\n100000 100000\n255\n"),
        Err(Refused::Unreadable)
    );
}

#[test]
fn a_refusal_never_becomes_a_gpui_image() {
    assert!(image_limits::image(F::Png, bombs::png(100_000, 100_000)).is_err());
}

#[test]
fn gif_with_one_frame_far_bigger_than_its_screen_is_refused() {
    let refused = assert_refused_quickly(F::Gif, &bombs::gif_big_frame(65_535, 65_535));
    assert!(matches!(refused, Refused::TooLarge(_)), "{refused:?}");
}

#[test]
fn svg_is_refused_whatever_it_declares() {
    // GPUI's resvg loads an SVG's `<image href>` (data URLs, local paths) and decodes it past the gate.
    assert_eq!(
        image_limits::check(F::Svg, &bombs::svg(10, 10)),
        Err(Refused::Unreadable)
    );
    assert_refused_quickly(F::Svg, &bombs::svg_wrapping_png(100_000));
    assert!(image_limits::image(F::Svg, bombs::svg(10, 10)).is_err());
}

#[test]
fn the_composer_and_viewer_share_one_cap() {
    assert_eq!(image_limits::MAX_SIDE, 16_384);
    assert_eq!(image_limits::MAX_DECODE_ALLOC, 256 << 20);
}
