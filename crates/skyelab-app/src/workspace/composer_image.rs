//! Images the agent can't take as they are: a TIFF (what macOS puts on the clipboard for a copied image) or one over
//! the attachment cap is decoded and sent as a PNG, scaled down until it fits.

use image::{DynamicImage, ImageFormat, imageops::FilterType};
use skyelab_agent::{Attachment, MAX_ATTACHMENT_BYTES};

/// Halving stops here: an image that won't fit at this width is refused, not shrunk to mush.
const MIN_WIDTH: u32 = 200;

/// `data` as an attachment the agent reads. Run it off the UI thread: a conversion decodes and encodes the image.
pub(super) fn sendable(name: &str, data: Vec<u8>) -> Result<Attachment, String> {
    let format = image::guess_format(&data).ok();
    let as_is = matches!(
        format,
        Some(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::Gif | ImageFormat::WebP)
    );
    // Only formats `image` decodes here: guess_format also matches text that starts like a netpbm header.
    let convert = format == Some(ImageFormat::Tiff) || (as_is && data.len() > MAX_ATTACHMENT_BYTES);
    if let Some(format) = format.filter(|_| convert) {
        let decoded = image::load_from_memory_with_format(&data, format);
        match decoded {
            Ok(img) => {
                let stem = std::path::Path::new(name)
                    .file_stem()
                    .map_or_else(|| "image".into(), |s| s.to_string_lossy());
                return Attachment::new(format!("{stem}.png"), png_under_cap(name, &img)?)
                    .map_err(|e| format!("{e:#}"));
            }
            // A JPEG over the cap that can't be decoded here: Attachment::new says it's too big.
            Err(_) if as_is => {}
            Err(e) => {
                return Err(format!(
                    "{name} is an image SkyeLab can't read ({e}); copy it as a PNG or JPEG"
                ));
            }
        }
    }
    Attachment::new(name, data).map_err(|e| format!("{e:#}"))
}

/// `img` as a PNG of at most [`MAX_ATTACHMENT_BYTES`], halving its width (and height) until it fits.
fn png_under_cap(name: &str, img: &DynamicImage) -> Result<Vec<u8>, String> {
    let mut width = img.width();
    loop {
        let scaled = match width < img.width() {
            true => {
                let height =
                    (u64::from(img.height()) * u64::from(width) / u64::from(img.width())).max(1);
                img.resize_exact(
                    width,
                    u32::try_from(height).unwrap_or(img.height()),
                    FilterType::Triangle,
                )
            }
            false => img.clone(),
        };
        let mut png = Vec::new();
        DynamicImage::ImageRgba8(scaled.to_rgba8())
            .write_to(&mut std::io::Cursor::new(&mut png), ImageFormat::Png)
            .map_err(|e| format!("{name}: {e}"))?;
        if png.len() <= MAX_ATTACHMENT_BYTES {
            return Ok(png);
        }
        if width / 2 < MIN_WIDTH {
            return Err(format!(
                "{name} is over {} MB even scaled down; crop it and try again",
                MAX_ATTACHMENT_BYTES >> 20
            ));
        }
        width /= 2;
    }
}
