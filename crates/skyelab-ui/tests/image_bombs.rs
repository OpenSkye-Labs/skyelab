//! The shared image gate refuses decompression bombs from their headers: quickly, and without allocating what the
//! header declares.

use gpui::ImageFormat as F;
use skyelab_ui::image_bombs as bombs;
use skyelab_ui::image_limits::{self, Refused};
use std::sync::Mutex;

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

const HEAP: usize = 8 << 20;
/// dhat allows one profiler a process.
static PROFILER: Mutex<()> = Mutex::new(());

/// `check` under dhat: its result, peak heap and every byte it allocated (the work, not wall time, which flakes).
fn measured_check(format: F, bytes: &[u8]) -> (Result<(u32, u32), Refused>, dhat::HeapStats) {
    let _one = PROFILER
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let _profiler = dhat::Profiler::builder().testing().build();
    let out = image_limits::check(format, bytes);
    (out, dhat::HeapStats::get())
}

fn assert_refused_quickly(format: F, bytes: &[u8]) -> Refused {
    let (out, heap) = measured_check(format, bytes);
    let refused = out.expect_err("a bomb is refused");
    assert!(
        heap.max_bytes < HEAP,
        "{format:?} refusal peaked at {heap:?}"
    );
    assert!(
        heap.total_bytes < HEAP as u64,
        "{format:?} refusal allocated {heap:?}"
    );
    refused
}

#[test]
fn png_declaring_100000_square_is_refused_as_too_large() {
    let refused = assert_refused_quickly(F::Png, &bombs::png(100_000, 100_000));
    assert!(matches!(refused, Refused::TooLarge(_)), "{refused:?}");
}

#[test]
fn png_under_the_side_cap_but_over_the_alloc_cap_is_refused() {
    const { assert!(12_000 * 10_000 * 4 > image_limits::MAX_DECODE_ALLOC) };
    assert!(12_000 * 10_000 * 4 < image::Limits::default().max_alloc.expect("a default"));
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
fn webp_declaring_100000_square_is_refused_as_too_large() {
    let refused = assert_refused_quickly(F::Webp, &bombs::webp(100_000, 100_000, 0));
    assert!(matches!(refused, Refused::TooLarge(_)), "{refused:?}");
}

#[test]
fn bmp_declaring_100000_square_is_refused_as_too_large() {
    let refused = assert_refused_quickly(F::Bmp, &bombs::bmp(100_000, 100_000));
    assert!(matches!(refused, Refused::TooLarge(_)), "{refused:?}");
}

#[test]
fn tiff_declaring_100000_square_is_refused_as_too_large() {
    let refused = assert_refused_quickly(F::Tiff, &bombs::tiff(100_000));
    assert!(matches!(refused, Refused::TooLarge(_)), "{refused:?}");
}

#[test]
fn a_16_bit_png_is_charged_its_decoded_size() {
    // 8000² RGBA16 is 512 MB decoded, then 256 MB more as RGBA8; at 4 bytes a pixel it would fit the cap.
    let refused = assert_refused_quickly(F::Png, &bombs::png_of_depth(8000, 8000, 16));
    assert!(matches!(refused, Refused::TooLarge(_)), "{refused:?}");
    assert!(image_limits::check(F::Png, &bombs::png_of_depth(64, 64, 16)).is_ok());
}

#[test]
fn many_big_frames_on_a_tiny_screen_are_refused() {
    let refused = assert_refused_quickly(F::Gif, &bombs::gif_big_frames(8192, 8192, 64));
    assert!(matches!(refused, Refused::TooLarge(_)), "{refused:?}");
}

#[test]
fn gif_with_thousands_of_full_canvas_frames_is_refused() {
    let bomb = bombs::gif(1000, 1000, 5000);
    assert!(bomb.len() < 128 << 10, "a small file: {} bytes", bomb.len());
    let refused = assert_refused_quickly(F::Gif, &bomb);
    assert!(matches!(refused, Refused::TooLarge(_)), "{refused:?}");
}

#[test]
fn animated_webp_whose_frames_pass_the_budget_is_refused() {
    let refused = assert_refused_quickly(F::Webp, &bombs::webp(1000, 1000, 500));
    assert!(matches!(refused, Refused::TooLarge(_)), "{refused:?}");
}

#[test]
fn a_webp_whose_exif_claims_past_the_file_is_refused() {
    // GPUI reads EXIF for the orientation, allocating the declared length first.
    assert_refused_quickly(F::Webp, &bombs::webp_exif_past_end(400 << 20));
    assert!(image_limits::check(F::Webp, &bombs::webp_exif_past_end(16)).is_ok());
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
fn a_truncated_png_is_unreadable() {
    assert_eq!(
        image_limits::check(F::Png, b"\x89PNG\r\n\x1a\n"),
        Err(Refused::Unreadable)
    );
}

#[test]
fn a_png_declared_as_jpeg_is_unreadable() {
    assert_eq!(
        image_limits::check(F::Jpeg, &bombs::real(image::ImageFormat::Png, 8)),
        Err(Refused::Unreadable)
    );
}

#[test]
fn ico_and_pnm_are_unreadable() {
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
    let refused = assert_refused_quickly(F::Gif, &bombs::gif_big_frames(65_535, 65_535, 1));
    assert!(matches!(refused, Refused::TooLarge(_)), "{refused:?}");
}

#[test]
fn svg_is_refused_whatever_it_declares() {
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
