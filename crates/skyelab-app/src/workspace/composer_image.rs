//! Images the agent can't take as they are: a TIFF (what macOS puts on the clipboard for a copied image), or a PNG
//! or JPEG over the attachment cap, is decoded and sent as a PNG, halved until it fits.

use image::{DynamicImage, ImageFormat, imageops::FilterType};
use skyelab_agent::{Attachment, MAX_ATTACHMENT_BYTES};

/// The biggest file read from disk to attach: a bigger one is refused unread. Over the attachment cap so that a
/// large image can still be read and shrunk.
pub(super) const MAX_FILE_READ: u64 = 64 << 20;
/// Decode limits for bytes from the clipboard or a dropped file, which may declare huge sides in a tiny file.
const MAX_SIDE: u32 = 16_384;
const MAX_DECODE_ALLOC: u64 = 256 << 20;
/// Halving stops before the longer side goes under this: an image that still doesn't fit is refused.
const MIN_SIDE: u32 = 200;

/// Whether [`sendable`] decodes and re-encodes `data`, which belongs off the UI thread.
pub(super) fn needs_conversion(data: &[u8]) -> bool {
    // An allowlist: guess_format also takes text that starts like a netpbm header for an image.
    match image::guess_format(data) {
        Ok(ImageFormat::Tiff) => true,
        // A GIF over the cap stays refused: re-encoding would drop its animation.
        Ok(ImageFormat::Png | ImageFormat::Jpeg) => data.len() > MAX_ATTACHMENT_BYTES,
        _ => false,
    }
}

/// `data` as an attachment the agent reads.
pub(super) fn sendable(name: &str, data: Vec<u8>) -> Result<Attachment, String> {
    if !needs_conversion(&data) {
        return Attachment::new(name, data).map_err(|e| format!("{e:#}"));
    }
    let img = decode(name, &data)?;
    let stem = std::path::Path::new(name)
        .file_stem()
        .map_or_else(|| "image".into(), |s| s.to_string_lossy());
    Attachment::new(format!("{stem}.png"), png_under_cap(name, &img)?).map_err(|e| format!("{e:#}"))
}

/// Decodes `data` within [`MAX_SIDE`] and [`MAX_DECODE_ALLOC`], refusing an image whose header declares more before
/// any pixels are read.
fn decode(name: &str, data: &[u8]) -> Result<DynamicImage, String> {
    let unreadable = || format!("{name} is an image SkyeLab can't read; copy it as a PNG or JPEG");
    let reader = || {
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(MAX_SIDE);
        limits.max_image_height = Some(MAX_SIDE);
        limits.max_alloc = Some(MAX_DECODE_ALLOC);
        let mut r = image::ImageReader::new(std::io::Cursor::new(data))
            .with_guessed_format()
            .map_err(|_| unreadable())?;
        r.limits(limits);
        Ok::<_, String>(r)
    };
    let too_big = |w: u32, h: u32| {
        format!("{name} is {w}×{h} pixels, more than SkyeLab converts; crop it and try again")
    };
    let (w, h) = reader()?.into_dimensions().map_err(|e| match e {
        image::ImageError::Limits(_) => {
            format!("{name} is bigger than SkyeLab converts; crop it and try again")
        }
        _ => unreadable(),
    })?;
    // RGBA8 is the most a decode keeps per pixel before png_under_cap's own copy.
    if w > MAX_SIDE || h > MAX_SIDE || u64::from(w) * u64::from(h) * 4 > MAX_DECODE_ALLOC {
        return Err(too_big(w, h));
    }
    reader()?.decode().map_err(|e| match e {
        image::ImageError::Limits(_) => too_big(w, h),
        _ => unreadable(),
    })
}

/// `img` as a PNG of at most [`MAX_ATTACHMENT_BYTES`], halving both sides until it fits.
fn png_under_cap(name: &str, img: &DynamicImage) -> Result<Vec<u8>, String> {
    let mut div = 1;
    loop {
        let rgba = match div {
            1 => img.to_rgba8(),
            _ => img
                .resize_exact(
                    (img.width() / div).max(1),
                    (img.height() / div).max(1),
                    FilterType::Triangle,
                )
                .to_rgba8(),
        };
        let mut png = Vec::new();
        DynamicImage::ImageRgba8(rgba)
            .write_to(&mut std::io::Cursor::new(&mut png), ImageFormat::Png)
            .map_err(|e| format!("{name}: {e}"))?;
        if png.len() <= MAX_ATTACHMENT_BYTES {
            return Ok(png);
        }
        if img.width().max(img.height()) / (div * 2) < MIN_SIDE {
            return Err(format!(
                "{name} is over {} MB even scaled down; crop it and try again",
                MAX_ATTACHMENT_BYTES >> 20
            ));
        }
        div *= 2;
    }
}
