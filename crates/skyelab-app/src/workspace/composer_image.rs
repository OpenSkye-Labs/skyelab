//! Images the agent can't take as they are: a TIFF (what macOS puts on the clipboard for a copied image), or a PNG
//! or JPEG over the attachment cap, is decoded and sent as a PNG, halved until it fits.

use crate::ui::image_limits::{self, Refused};
use image::{DynamicImage, ImageFormat, imageops::FilterType};
use skyelab_agent::{Attachment, MAX_ATTACHMENT_BYTES};

/// The biggest file read from disk to attach: a bigger one is refused unread. Over the attachment cap so that a
/// large image can still be read and shrunk.
pub(super) const MAX_FILE_READ: u64 = 64 << 20;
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
pub(in crate::workspace) fn sendable(name: &str, data: Vec<u8>) -> Result<Attachment, String> {
    if !needs_conversion(&data) {
        return Attachment::new(name, data).map_err(|e| format!("{e:#}"));
    }
    let img = decode(name, &data)?;
    let stem = std::path::Path::new(name)
        .file_stem()
        .map_or_else(|| "image".into(), |s| s.to_string_lossy());
    Attachment::new(format!("{stem}.png"), png_under_cap(name, &img)?).map_err(|e| format!("{e:#}"))
}

/// Decodes `data` within the shared image limits, refusing an image whose header declares more before any pixels
/// are read.
fn decode(name: &str, data: &[u8]) -> Result<DynamicImage, String> {
    image_limits::decode(data).map_err(|refused| match refused {
        Refused::TooLarge(Some((w, h))) => {
            format!("{name} is {w}×{h} pixels, more than SkyeLab converts; crop it and try again")
        }
        Refused::TooLarge(None) => {
            format!("{name} is bigger than SkyeLab converts; crop it and try again")
        }
        Refused::Unreadable => {
            format!("{name} is an image SkyeLab can't read; copy it as a PNG or JPEG")
        }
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
