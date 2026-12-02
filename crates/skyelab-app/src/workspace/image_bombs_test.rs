//! #240: every path that shows untrusted image bytes refuses a decompression bomb from its header, quickly, and
//! never hands the bytes to GPUI's decoder. (The heap the gate itself takes is measured with dhat in skyelab-ui's
//! `tests/image_bombs.rs`; a global allocator here would slow every app test.)

use super::image_viewer::images_of;
use crate::ui::image_bombs as bombs;
#[cfg(unix)]
use gpui::TestAppContext;
use std::time::{Duration, Instant};

const QUICK: Duration = Duration::from_secs(1);

fn quick<T>(what: &str, f: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let out = f();
    assert!(start.elapsed() < QUICK, "{what} took {:?}", start.elapsed());
    out
}

#[test]
fn a_bomb_attachment_gets_no_gpui_image() {
    let files = [
        skyelab_agent::Attachment::new("bomb.png", bombs::png(100_000, 100_000)).expect("a PNG"),
        skyelab_agent::Attachment::new("frames.gif", bombs::gif(1000, 1000, 5000)).expect("a GIF"),
        skyelab_agent::Attachment::new("ok.png", bombs::real(image::ImageFormat::Png, 8))
            .expect("a PNG"),
    ];
    let sent = quick("images_of", || images_of(&files));
    assert_eq!(sent.len(), 3, "every image keeps its tile");
    assert!(sent[0].1.is_none(), "the PNG bomb is refused");
    assert!(sent[1].1.is_none(), "the GIF frame bomb is refused");
    assert!(sent[2].1.is_some(), "a real image still draws");
}

/// The refused tile as the timeline draws it, under a sent prompt: its text inside the tile, its AX name saying why.
/// The test window doesn't reproduce the live overflow a `w_full` text div had (docs/gpui/images.md).
#[cfg(unix)] // the thread view's fake agent is a shell script
#[gpui::test]
fn a_refused_thumbnail_says_so(cx: &mut TestAppContext) {
    use super::thread_model::{Items, Record, apply};
    let bin = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = super::claude_folded_turns_test::one_view(cx, skyelab_core::Provider::Claude, bin, None);
    let files = [skyelab_agent::Attachment::new("bomb.png", bombs::png(100_000, 100_000))
        .expect("a PNG")];
    let mut items = Items::default();
    apply(&mut items, &Record::Prompt("go".into()));
    one.view.update(cx, |v, cx| {
        v.keep_images("go", &files);
        v.items = items;
        v.lists.reset(v.items.len(), cx);
        cx.notify();
    });
    cx.run_until_parked();
    let tile = cx
        .debug_bounds("sent-image-refused")
        .expect("the tile reads Too large to preview");
    let text = cx
        .debug_bounds("sent-image-refused-text")
        .expect("its text is drawn");
    assert!(
        text.left() >= tile.left() && text.right() <= tile.right(),
        "the text wraps inside the 72 px tile: {text:?} in {tile:?}"
    );
    let names: Vec<String> = crate::ui::test_support::tree(cx)
        .iter()
        .filter_map(|s| s.label().map(str::to_owned))
        .collect();
    assert!(
        names.iter().any(|n| n == "Image bomb.png, too large to preview"),
        "{names:?}"
    );
}

#[test]
fn the_preview_tab_refuses_a_bomb_file() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("bomb.png");
    std::fs::write(&path, bombs::png(100_000, 100_000)).expect("write");
    let err = quick("preview::image", || super::files::preview_image(&path))
        .expect_err("refused");
    assert_eq!(err.to_string(), "This image is too large to preview.");
}

#[test]
fn a_device_screenshot_bomb_is_not_kept() {
    let err = quick("screenshot_image", || {
        super::devices::screenshot_image(bombs::png(100_000, 100_000))
    })
    .expect_err("refused");
    assert_eq!(err, "The screenshot is too large to preview");
    assert!(super::devices::screenshot_image(bombs::real(image::ImageFormat::Png, 8)).is_ok());
}

#[test]
fn the_composer_refuses_a_bomb_through_the_shared_gate() {
    let err = quick("sendable", || {
        super::thread::composer::sendable("bomb.tiff", bombs::tiff(100_000))
    })
    .expect_err("refused");
    assert!(err.contains("bomb.tiff"), "{err}");
}

#[test]
fn mermaid_refuses_a_huge_diagram() {
    let svg = String::from_utf8(bombs::svg(100_000, 100_000)).expect("utf-8");
    let err = quick("rasterize", || super::mermaid::rasterize(&svg)).expect_err("refused");
    assert!(err.contains("too large to draw"), "{err}");
}
