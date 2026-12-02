//! The one gate for image bytes SkyeLab didn't make (attachments, repo files, agent replies, page snapshots, device
//! screenshots): their header is measured before GPUI or our own code decodes them, so a small file that declares
//! a huge image (or thousands of frames) is refused instead of allocating gigabytes.

use gpui::{Image, ImageFormat};
use image::DynamicImage;
use std::io::Cursor;
use std::sync::Arc;

/// The longest side decoded.
pub const MAX_SIDE: u32 = 16_384;
/// The most a decode may allocate: the decoder's own buffer plus GPUI's RGBA8 copy, every frame of an animation
/// counted (GPUI keeps them all).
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
    use image::ImageDecoder as _;
    let mut reader = image::ImageReader::with_format(Cursor::new(bytes), format);
    reader.limits(limits());
    let decoder = reader.into_decoder().map_err(header_refusal)?;
    let (w, h) = decoder.dimensions();
    if w > MAX_SIDE || h > MAX_SIDE {
        return Err(Refused::TooLarge(Some((w, h))));
    }
    let rgba = u64::from(w) * u64::from(h) * 4;
    // GPUI decodes at the file's own pixel type, then copies to RGBA8 unless it already is.
    let copy = match decoder.color_type() {
        image::ColorType::Rgba8 => 0,
        _ => rgba,
    };
    budget(w, h, decoder.total_bytes().saturating_add(copy))?;
    match format {
        image::ImageFormat::Gif => gif_frames(bytes, w, h)?,
        image::ImageFormat::WebP => webp_frames(bytes, w, h)?,
        _ => {}
    }
    Ok((w, h))
}

/// BMP and WebP report a header past their own size limit as a decoding error (`ImageTooLarge`), not a limits one.
fn header_refusal(e: image::ImageError) -> Refused {
    match e {
        image::ImageError::Limits(_) => Refused::TooLarge(None),
        image::ImageError::Decoding(e) if format!("{e:?}").contains("ImageTooLarge") => {
            Refused::TooLarge(None)
        }
        _ => Refused::Unreadable,
    }
}

fn budget(w: u32, h: u32, bytes: u64) -> Result<(), Refused> {
    match bytes > MAX_DECODE_ALLOC {
        true => Err(Refused::TooLarge(Some((w, h)))),
        false => Ok(()),
    }
}

/// Every GIF frame is kept at canvas size, after being decoded at its own declared size (image's GIF decoder sets
/// no limits). Read from frame headers only: `read_next_frame` reserves a buffer by the declared size first.
fn gif_frames(bytes: &[u8], w: u32, h: u32) -> Result<(), Refused> {
    let mut options = gif::DecodeOptions::new();
    options.skip_frame_decoding(true);
    let mut decoder = options
        .read_info(Cursor::new(bytes))
        .map_err(|_| Refused::Unreadable)?;
    let canvas = u64::from(w) * u64::from(h) * 4;
    let mut total = 0u64;
    loop {
        match decoder.next_frame_info() {
            Ok(Some(frame)) => {
                let own = u64::from(frame.width) * u64::from(frame.height) * 4;
                total = total.saturating_add(canvas.max(own));
                budget(w, h, total)?;
            }
            Ok(None) => return Ok(()),
            Err(_) => return Err(Refused::Unreadable),
        }
    }
}

/// Every animated WebP frame is kept at canvas size. A metadata chunk claiming more than the file holds is refused:
/// GPUI reads EXIF for the orientation, and the decoder allocates a chunk's declared length before reading it.
fn webp_frames(bytes: &[u8], w: u32, h: u32) -> Result<(), Refused> {
    let mut decoder =
        image_webp::WebPDecoder::new(Cursor::new(bytes)).map_err(|_| Refused::Unreadable)?;
    decoder.set_memory_limit(bytes.len());
    decoder.exif_metadata().map_err(|_| Refused::Unreadable)?;
    decoder.icc_profile().map_err(|_| Refused::Unreadable)?;
    if decoder.is_animated() {
        let canvas = u64::from(w) * u64::from(h) * 4;
        budget(w, h, canvas.saturating_mul(decoder.num_frames().into()))?;
    }
    Ok(())
}
