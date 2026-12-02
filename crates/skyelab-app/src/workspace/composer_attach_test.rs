//! Pasted and dropped images the agent can't read as they are (TIFF, the macOS clipboard's usual flavor) go in as
//! PNGs under the cap, and an attach error clears instead of staying under the composer (#237).

use super::super::composer_review_test::{send, settle, slow_claude, view_with};
use super::composer_image::sendable;
use gpui::{ClipboardEntry, ClipboardItem, Image, ImageFormat, VisualTestContext};
use skyelab_agent::{AttachmentKind, MAX_ATTACHMENT_BYTES};
use std::time::Duration;

/// A `w`×`h` image of noise (which PNG can't squeeze) encoded as `format`.
fn noise(w: u32, h: u32, format: image::ImageFormat) -> Vec<u8> {
    let mut seed = 0x2545_f491_u32;
    let img = image::RgbaImage::from_fn(w, h, |_, _| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        image::Rgba(seed.to_le_bytes())
    });
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut out, format)
        .expect("encode");
    out.into_inner()
}

fn tiff_paste(w: u32, h: u32) -> ClipboardItem {
    let tiff = noise(w, h, image::ImageFormat::Tiff);
    ClipboardItem {
        entries: vec![ClipboardEntry::Image(Image::from_bytes(
            ImageFormat::Tiff,
            tiff,
        ))],
    }
}

fn error(view: &gpui::Entity<super::ThreadView>, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |t, _| {
        t.composer.attach_error.as_ref().map(|(e, _)| e.to_string())
    })
}

/// Pastes bytes that are no image, PDF or text, so the attach error shows.
fn paste_garbage(view: &gpui::Entity<super::ThreadView>, cx: &mut VisualTestContext) {
    let garbage = ClipboardItem {
        entries: vec![ClipboardEntry::Image(Image::from_bytes(
            ImageFormat::Bmp,
            vec![0xFF, 0x00, 0xFE, 0x01],
        ))],
    };
    view.update(cx, |t, cx| t.attach_clipboard(&garbage, cx));
    cx.run_until_parked();
    assert!(error(view, cx).is_some(), "the refused paste says why");
}

#[gpui::test]
fn pasted_tiff_attaches_as_png(cx: &mut gpui::TestAppContext) {
    let (_home, _dir, _config, view, cx) = view_with(cx, None);
    let taken = view.update(cx, |t, cx| t.attach_clipboard(&tiff_paste(40, 30), cx));
    assert!(taken);
    cx.run_until_parked();
    let (name, kind, data) = view.read_with(cx, |t, _| {
        let a = t.composer.attachments.first().expect("a chip");
        (a.name.clone(), a.kind, a.data.clone())
    });
    assert_eq!(name, "pasted-1.png");
    assert_eq!(kind, AttachmentKind::Image("image/png"));
    let back = image::load_from_memory_with_format(&data, image::ImageFormat::Png).expect("a PNG");
    assert_eq!((back.width(), back.height()), (40, 30));
    assert_eq!(error(&view, cx), None);
}

#[test]
fn an_oversized_image_shrinks_under_the_cap() {
    // Uncompressed noise: well over the cap as a TIFF, and still over it as a full-size PNG.
    let tiff = noise(1500, 1000, image::ImageFormat::Tiff);
    assert!(tiff.len() > MAX_ATTACHMENT_BYTES);
    let a = sendable("shot.tiff", tiff).expect("shrunk to fit");
    assert!(
        a.data.len() <= MAX_ATTACHMENT_BYTES,
        "{} bytes",
        a.data.len()
    );
    assert_eq!(a.name, "shot.png");
    let back = image::load_from_memory(&a.data).expect("a PNG");
    assert!(back.width() < 1500, "scaled down, {} px wide", back.width());
    // A PNG over the cap is shrunk the same way rather than refused.
    let png = noise(1500, 1000, image::ImageFormat::Png);
    assert!(png.len() > MAX_ATTACHMENT_BYTES);
    let a = sendable("big.png", png).expect("shrunk to fit");
    assert!(a.data.len() <= MAX_ATTACHMENT_BYTES);
    // A broken TIFF says it is an image that can't be read, not that it isn't one.
    let e = sendable("x.tiff", b"II*\0not a tiff".to_vec()).expect_err("unreadable");
    assert_eq!(
        e,
        "x.tiff is an image SkyeLab can't read; copy it as a PNG or JPEG"
    );
    // One the agent reads as it is stays byte for byte.
    let small = noise(8, 8, image::ImageFormat::Png);
    assert_eq!(sendable("s.png", small.clone()).expect("png").data, small);
}

#[gpui::test]
fn a_dropped_tiff_file_attaches_as_png(cx: &mut gpui::TestAppContext) {
    let (home, _dir, _config, view, cx) = view_with(cx, None);
    let file = home.path().join("scan.tiff");
    std::fs::write(&file, noise(20, 10, image::ImageFormat::Tiff)).expect("write");
    view.update(cx, |t, cx| t.attach_paths(vec![file], cx));
    settle(cx, |cx| {
        view.read_with(cx, |t, _| !t.composer.attachments.is_empty())
    });
    let (name, kind) = view.read_with(cx, |t, _| {
        (
            t.composer.attachments[0].name.clone(),
            t.composer.attachments[0].kind,
        )
    });
    assert_eq!(
        (name.as_str(), kind),
        ("scan.png", AttachmentKind::Image("image/png"))
    );
}

#[gpui::test]
fn a_paste_that_isnt_an_image_says_so(cx: &mut gpui::TestAppContext) {
    let (_home, _dir, _config, view, cx) = view_with(cx, None);
    paste_garbage(&view, cx);
    let e = error(&view, cx).expect("why");
    assert!(e.contains("isn't an image"), "{e}");
    assert!(view.read_with(cx, |t, _| t.composer.attachments.is_empty()));
}

#[gpui::test]
fn attach_error_clears_on_the_next_attach(cx: &mut gpui::TestAppContext) {
    let (_home, _dir, _config, view, cx) = view_with(cx, None);
    paste_garbage(&view, cx);
    view.update(cx, |t, cx| t.attach_clipboard(&tiff_paste(4, 4), cx));
    cx.run_until_parked();
    assert_eq!(error(&view, cx), None);
}

#[gpui::test]
fn attach_error_clears_on_an_edit(cx: &mut gpui::TestAppContext) {
    let (_home, _dir, _config, view, cx) = view_with(cx, None);
    paste_garbage(&view, cx);
    view.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.simulate_input("x");
    cx.run_until_parked();
    assert_eq!(error(&view, cx), None);
}

#[gpui::test]
fn attach_error_clears_on_a_send(cx: &mut gpui::TestAppContext) {
    let home = tempfile::tempdir().expect("tempdir");
    let bin = slow_claude(home.path());
    let (_home, _dir, _config, view, cx) = view_with(cx, Some(bin));
    paste_garbage(&view, cx);
    send(&view, "hi", cx);
    assert_eq!(error(&view, cx), None);
}

#[gpui::test]
fn attach_error_clears_after_a_while(cx: &mut gpui::TestAppContext) {
    let (_home, _dir, _config, view, cx) = view_with(cx, None);
    paste_garbage(&view, cx);
    cx.executor().advance_clock(Duration::from_secs(2));
    assert!(error(&view, cx).is_some(), "it stays long enough to read");
    cx.executor().advance_clock(super::ATTACH_ERROR_FOR);
    cx.run_until_parked();
    assert_eq!(error(&view, cx), None);
}

#[gpui::test]
fn attach_error_can_be_dismissed(cx: &mut gpui::TestAppContext) {
    let (_home, _dir, _config, view, cx) = view_with(cx, None);
    paste_garbage(&view, cx);
    view.update(cx, |t, cx| t.dismiss_attach_error(cx));
    assert_eq!(error(&view, cx), None);
}

#[gpui::test]
fn a_dropped_tiff_over_the_cap_attaches_shrunk(cx: &mut gpui::TestAppContext) {
    let (home, _dir, _config, view, cx) = view_with(cx, None);
    let file = home.path().join("scan.tiff");
    let tiff = noise(1500, 1000, image::ImageFormat::Tiff);
    assert!(tiff.len() > MAX_ATTACHMENT_BYTES);
    std::fs::write(&file, tiff).expect("write");
    view.update(cx, |t, cx| t.attach_paths(vec![file], cx));
    settle(cx, |cx| {
        view.read_with(cx, |t, _| {
            !t.composer.attachments.is_empty() || t.composer.attach_error.is_some()
        })
    });
    assert_eq!(error(&view, cx), None, "converted, not refused unread");
    let a = view.read_with(cx, |t, _| t.composer.attachments[0].clone());
    assert_eq!(a.name, "scan.png");
    assert!(a.data.len() <= MAX_ATTACHMENT_BYTES);
}

#[gpui::test]
fn a_newer_attach_error_outlives_the_older_timer(cx: &mut gpui::TestAppContext) {
    let (_home, _dir, _config, view, cx) = view_with(cx, None);
    paste_garbage(&view, cx);
    cx.executor().advance_clock(super::ATTACH_ERROR_FOR / 2);
    paste_garbage(&view, cx);
    cx.executor()
        .advance_clock(super::ATTACH_ERROR_FOR / 2 + Duration::from_secs(1));
    cx.run_until_parked();
    assert!(
        error(&view, cx).is_some(),
        "the first error's timer was dropped with it"
    );
}

#[gpui::test]
fn a_png_paste_lands_before_a_send_right_after_it(cx: &mut gpui::TestAppContext) {
    let (_home, _dir, _config, view, cx) = view_with(cx, None);
    let png = ClipboardItem {
        entries: vec![ClipboardEntry::Image(Image::from_bytes(
            ImageFormat::Png,
            noise(8, 8, image::ImageFormat::Png),
        ))],
    };
    // Same update, no run_until_parked: a send in the next keystroke takes the chip with it.
    let n = view.update(cx, |t, cx| {
        t.attach_clipboard(&png, cx);
        t.composer.attachments.len()
    });
    assert_eq!(n, 1);
}

/// A 100-odd byte TIFF whose header declares 100000×100000 8-bit gray pixels (10 GB decoded).
fn bomb_tiff() -> Vec<u8> {
    let side = 100_000u32;
    let mut t = b"II*\0".to_vec();
    t.extend(8u32.to_le_bytes()); // the IFD follows the header
    let entries: [(u16, u16, u32); 8] = [
        (256, 4, side),     // ImageWidth, LONG
        (257, 4, side),     // ImageLength
        (258, 3, 8),        // BitsPerSample, SHORT
        (259, 3, 1),        // Compression: none
        (262, 3, 1),        // Photometric: black is zero
        (273, 4, 0),        // StripOffsets
        (278, 4, side),     // RowsPerStrip
        (279, 4, u32::MAX), // StripByteCounts: more than 4 GB
    ];
    t.extend((entries.len() as u16).to_le_bytes());
    for (tag, kind, value) in entries {
        t.extend(tag.to_le_bytes());
        t.extend(kind.to_le_bytes());
        t.extend(1u32.to_le_bytes());
        match kind {
            3 => t.extend([(value as u16).to_le_bytes(), [0, 0]].concat()),
            _ => t.extend(value.to_le_bytes()),
        }
    }
    t.extend(0u32.to_le_bytes()); // no next IFD
    t
}

#[test]
fn a_tiff_declaring_huge_sides_is_refused_before_decoding() {
    let bomb = bomb_tiff();
    assert!(bomb.len() < 200);
    let start = std::time::Instant::now();
    let e = sendable("bomb.tiff", bomb).expect_err("refused");
    assert!(
        start.elapsed() < Duration::from_secs(1),
        "{:?}",
        start.elapsed()
    );
    assert!(e.starts_with("bomb.tiff is"), "{e}");
    assert!(
        e.contains("more than SkyeLab converts") || e.contains("bigger than SkyeLab converts"),
        "{e}"
    );
}

#[gpui::test]
fn two_pastes_converting_at_once_get_their_own_names(cx: &mut gpui::TestAppContext) {
    let (_home, _dir, _config, view, cx) = view_with(cx, None);
    view.update(cx, |t, cx| {
        t.attach_clipboard(&tiff_paste(4, 4), cx);
        t.attach_clipboard(&tiff_paste(4, 4), cx);
    });
    cx.run_until_parked();
    let mut names = view.read_with(cx, |t, _| {
        t.composer
            .attachments
            .iter()
            .map(|a| a.name.clone())
            .collect::<Vec<_>>()
    });
    names.sort();
    assert_eq!(names, ["pasted-1.png", "pasted-2.png"]);
}
