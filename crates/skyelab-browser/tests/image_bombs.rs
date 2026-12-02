use skyelab_browser::encode_png;
use skyelab_browser::page::PageShot;
use skyelab_ui::image_bombs as bombs;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

const HEAP: usize = 8 << 20;
const TIME: Duration = Duration::from_secs(1);
/// dhat allows one profiler a process.
static PROFILER: Mutex<()> = Mutex::new(());

fn assert_refused_quickly<T: std::fmt::Debug>(what: &str, f: impl FnOnce() -> anyhow::Result<T>) {
    let _one = PROFILER
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let _profiler = dhat::Profiler::builder().testing().build();
    let start = Instant::now();
    let out = f();
    let took = start.elapsed();
    let heap = dhat::HeapStats::get().max_bytes;
    assert!(out.is_err(), "{what}: a bomb is refused: {out:?}");
    assert!(took < TIME, "{what} took {took:?}");
    assert!(heap < HEAP, "{what} peaked at {heap} bytes");
}

fn page(image: Vec<u8>) -> PageShot {
    PageShot {
        image,
        content_height: 100,
        blocked: Vec::new(),
    }
}

#[test]
fn browser_screenshot_refuses_a_100000_square_snapshot() {
    let bomb = bombs::png(100_000, 100_000);
    assert_refused_quickly("encode_png", || encode_png(&bomb));
}

#[test]
fn browser_screenshot_refuses_a_snapshot_under_image_s_default_but_over_our_cap() {
    const { assert!(12_000 * 10_000 * 4 > skyelab_ui::image_limits::MAX_DECODE_ALLOC) };
    assert!(12_000 * 10_000 * 4 < image::Limits::default().max_alloc.expect("a default"));
    let bomb = bombs::png(12_000, 10_000);
    assert_refused_quickly("encode_png", || encode_png(&bomb));
}

#[test]
fn html_card_refuses_a_100000_square_snapshot() {
    let shot = page(bombs::png(100_000, 100_000));
    assert_refused_quickly("to_png", || shot.to_png());
}

#[test]
fn html_card_refuses_a_snapshot_under_image_s_default_but_over_our_cap() {
    let shot = page(bombs::png(12_000, 10_000));
    assert_refused_quickly("to_png", || shot.to_png());
}

#[test]
fn a_real_snapshot_still_encodes() {
    let shot = page(bombs::real(image::ImageFormat::Tiff, 32));
    assert!(shot.to_png().is_ok());
    assert!(encode_png(&shot.image).is_ok());
}
