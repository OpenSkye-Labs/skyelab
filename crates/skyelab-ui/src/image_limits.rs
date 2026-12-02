//! The one gate for image bytes SkyeLab didn't make (attachments, repo files, agent replies, page snapshots, device
//! screenshots): their header is measured before GPUI or our own code decodes them, so a small file that declares
//! a huge image (or thousands of frames) is refused instead of allocating gigabytes.

use gpui::{Image, ImageFormat};
use image::DynamicImage;
use std::io::Cursor;
use std::sync::Arc;

/// The longest side decoded.
pub const MAX_SIDE: u32 = 16_384;
/// The most a decode may allocate, every frame of an animation counted (GPUI keeps them all).
pub const MAX_DECODE_ALLOC: u64 = 256 << 20;

/// Why an image isn't decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// It declares more than [`MAX_SIDE`] or [`MAX_DECODE_ALLOC`]; its size, when its header gave one.
    TooLarge(Option<(u32, u32)>),
    /// Its header can't be read as the format it claims, or it's a format the gate doesn't measure (SVG included).
    Unreadable,
}

impl Refused {
    /// What a viewer shows in the image's place.
    pub fn message(self) -> &'static str {
        match self {
            Refused::TooLarge(_) => "Image too large to preview",
            Refused::Unreadable => "Image can't be previewed",
        }
    }
}

/// `image`'s decode limits at [`MAX_SIDE`] and [`MAX_DECODE_ALLOC`].
pub fn limits() -> image::Limits {
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(MAX_DECODE_ALLOC);
    limits
}

/// The size `bytes` declare as `format`, if decoding them stays within the limits.
pub fn check(format: ImageFormat, bytes: &[u8]) -> Result<(u32, u32), Refused> {
    let format = match format {
        ImageFormat::Png => image::ImageFormat::Png,
        ImageFormat::Jpeg => image::ImageFormat::Jpeg,
        ImageFormat::Gif => image::ImageFormat::Gif,
        ImageFormat::Webp => image::ImageFormat::WebP,
        ImageFormat::Bmp => image::ImageFormat::Bmp,
        ImageFormat::Tiff => image::ImageFormat::Tiff,
        // GPUI's resvg loads an SVG's `<image href>` (data URLs, local paths) past this gate.
        ImageFormat::Svg | ImageFormat::Ico | ImageFormat::Pnm => return Err(Refused::Unreadable),
    };
    measure(format, bytes)
}

/// `bytes` as an image GPUI may decode, once [`check`] passes.
pub fn image(format: ImageFormat, bytes: Vec<u8>) -> Result<Arc<Image>, Refused> {
    check(format, &bytes)?;
    Ok(Arc::new(Image::from_bytes(format, bytes)))
}

/// Decodes `bytes` (its format guessed) within the limits, for code that re-encodes the pixels itself.
pub fn decode(bytes: &[u8]) -> Result<DynamicImage, Refused> {
    let format = image::guess_format(bytes).map_err(|_| Refused::Unreadable)?;
    let (w, h) = measure(format, bytes)?;
    let mut reader = image::ImageReader::with_format(Cursor::new(bytes), format);
    reader.limits(limits());
    reader.decode().map_err(|e| match e {
        image::ImageError::Limits(_) => Refused::TooLarge(Some((w, h))),
        _ => Refused::Unreadable,
    })
}

fn measure(format: image::ImageFormat, bytes: &[u8]) -> Result<(u32, u32), Refused> {
    let mut reader = image::ImageReader::with_format(Cursor::new(bytes), format);
    reader.limits(limits());
    let (w, h) = reader.into_dimensions().map_err(|e| match e {
        image::ImageError::Limits(_) => Refused::TooLarge(None),
        _ => Refused::Unreadable,
    })?;
    within(w, h, 1)?;
    let frames = match format {
        image::ImageFormat::Gif => gif_frames(bytes, w, h)?,
        image::ImageFormat::WebP => webp_frames(bytes)?,
        _ => 1,
    };
    within(w, h, frames)?;
    Ok((w, h))
}

/// Refuses `frames` of `w`×`h` RGBA past the caps.
fn within(w: u32, h: u32, frames: u64) -> Result<(), Refused> {
    let bytes = u64::from(w) * u64::from(h) * 4;
    if w > MAX_SIDE || h > MAX_SIDE || bytes.saturating_mul(frames) > MAX_DECODE_ALLOC {
        return Err(Refused::TooLarge(Some((w, h))));
    }
    Ok(())
}

/// A GIF's frame count from frame headers only (`read_next_frame` reserves a buffer by the declared size first).
/// Each frame is also decoded at its own declared size (image's GIF decoder sets no limits), so that size must pass
/// too; the count stops once the budget is passed.
fn gif_frames(bytes: &[u8], w: u32, h: u32) -> Result<u64, Refused> {
    let mut options = gif::DecodeOptions::new();
    options.skip_frame_decoding(true);
    let mut decoder = options
        .read_info(Cursor::new(bytes))
        .map_err(|_| Refused::Unreadable)?;
    let mut frames = 0;
    loop {
        match decoder.next_frame_info() {
            Ok(Some(frame)) => {
                within(frame.width.into(), frame.height.into(), 1)?;
                frames += 1;
                within(w, h, frames)?;
            }
            Ok(None) => return Ok(frames.max(1)),
            Err(_) => return Err(Refused::Unreadable),
        }
    }
}

/// An animated WebP's frame count, from its chunk headers.
fn webp_frames(bytes: &[u8]) -> Result<u64, Refused> {
    let decoder =
        image_webp::WebPDecoder::new(Cursor::new(bytes)).map_err(|_| Refused::Unreadable)?;
    Ok(match decoder.is_animated() {
        true => u64::from(decoder.num_frames()).max(1),
        false => 1,
    })
}
