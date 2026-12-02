//! Tiny image files whose headers declare far more pixels (or frames) than they carry: decompression bombs for
//! the `image_limits` tests here and in skyelab-browser and skyelab-app. Test builds only (`test-support`).

fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in data {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
    }
    !c
}

fn png_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    let mut typed = kind.to_vec();
    typed.extend(data);
    out.extend(&typed);
    out.extend(crc32(&typed).to_be_bytes());
}

/// An RGBA PNG declaring `w`×`h` with an empty IDAT: about 60 bytes.
pub fn png(w: u32, h: u32) -> Vec<u8> {
    png_of_depth(w, h, 8)
}

/// [`png`] at `depth` bits a channel (16 decodes to 8 bytes a pixel).
pub fn png_of_depth(w: u32, h: u32, depth: u8) -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = w.to_be_bytes().to_vec();
    ihdr.extend(h.to_be_bytes());
    ihdr.extend([depth, 6, 0, 0, 0]);
    png_chunk(&mut out, b"IHDR", &ihdr);
    png_chunk(&mut out, b"IDAT", &[0x78, 0x9c, 0x03, 0, 0, 0, 0, 1]);
    png_chunk(&mut out, b"IEND", &[]);
    out
}

/// A GIF with a `w`×`h` canvas and `frames` 1×1 frames: ~21 bytes a frame, each decoded at full canvas size.
pub fn gif(w: u16, h: u16, frames: usize) -> Vec<u8> {
    let mut out = b"GIF89a".to_vec();
    out.extend(w.to_le_bytes());
    out.extend(h.to_le_bytes());
    out.extend([0, 0, 0]);
    for _ in 0..frames {
        out.push(0x2C);
        out.extend([0, 0, 0, 0, 1, 0, 1, 0, 0x80]);
        out.extend([0, 0, 0, 255, 255, 255]);
        out.extend([2, 2, 0x44, 0x01, 0]);
    }
    out.push(0x3B);
    out
}

/// A GIF with a 1×1 screen and `frames` frames each declaring `w`×`h` (decoded at its own size, not the screen's).
pub fn gif_big_frames(w: u16, h: u16, frames: usize) -> Vec<u8> {
    let mut out = b"GIF89a".to_vec();
    out.extend(1u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend([0, 0, 0]);
    for _ in 0..frames {
        out.extend([0x2C, 0, 0, 0, 0]);
        out.extend(w.to_le_bytes());
        out.extend(h.to_le_bytes());
        out.extend([0x80, 0, 0, 0, 255, 255, 255]);
        out.extend([2, 2, 0x44, 0x01, 0]);
    }
    out.push(0x3B);
    out
}

/// A baseline gray JPEG declaring `w`×`h`, cut off after its scan header.
pub fn jpeg(w: u16, h: u16) -> Vec<u8> {
    let mut out = vec![0xFF, 0xD8, 0xFF, 0xDB, 0, 67, 0];
    out.extend([1u8; 64]);
    out.extend([0xFF, 0xC0, 0, 11, 8]);
    out.extend(h.to_be_bytes());
    out.extend(w.to_be_bytes());
    out.extend([1, 1, 0x11, 0, 0xFF, 0xC4, 0, 20, 0x00]);
    let mut counts = [0u8; 16];
    counts[0] = 1;
    out.extend(counts);
    out.push(0);
    out.extend([0xFF, 0xDA, 0, 8, 1, 1, 0, 0, 63, 0, 0, 0xFF, 0xD9]);
    out
}

/// A WebP (VP8X) declaring a `w`×`h` canvas; with `frames` > 0, animated with that many empty ANMF chunks.
pub fn webp(w: u32, h: u32, frames: u32) -> Vec<u8> {
    let mut body = b"WEBP".to_vec();
    body.extend(b"VP8X");
    body.extend(10u32.to_le_bytes());
    body.push(if frames > 0 { 0x02 } else { 0 });
    body.extend([0, 0, 0]);
    body.extend(&(w - 1).to_le_bytes()[..3]);
    body.extend(&(h - 1).to_le_bytes()[..3]);
    if frames > 0 {
        body.extend(b"ANIM");
        body.extend(6u32.to_le_bytes());
        body.extend([0; 6]);
        for _ in 0..frames {
            body.extend(b"ANMF");
            body.extend(24u32.to_le_bytes());
            body.extend([0; 24]);
        }
    }
    let mut out = b"RIFF".to_vec();
    out.extend((body.len() as u32).to_le_bytes());
    out.extend(body);
    out
}

/// A real 8×8 extended WebP whose EXIF chunk declares `exif` bytes, far past the end of the file.
pub fn webp_exif_past_end(exif: u32) -> Vec<u8> {
    let simple = real(image::ImageFormat::WebP, 8);
    let mut body = b"WEBP".to_vec();
    body.extend(b"VP8X");
    body.extend(10u32.to_le_bytes());
    body.extend([0x08, 0, 0, 0]);
    body.extend(&7u32.to_le_bytes()[..3]);
    body.extend(&7u32.to_le_bytes()[..3]);
    body.extend(&simple[12..]);
    body.extend(b"EXIF");
    body.extend(exif.to_le_bytes());
    body.extend([0; 16]);
    let mut out = b"RIFF".to_vec();
    out.extend((body.len() as u32).to_le_bytes());
    out.extend(body);
    out
}

/// A 32-bit BMP declaring `w`×`h` with no pixel data.
pub fn bmp(w: i32, h: i32) -> Vec<u8> {
    let mut out = b"BM".to_vec();
    out.extend(70u32.to_le_bytes());
    out.extend([0; 4]);
    out.extend(54u32.to_le_bytes());
    out.extend(40u32.to_le_bytes());
    out.extend(w.to_le_bytes());
    out.extend(h.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(32u16.to_le_bytes());
    out.extend([0; 40]);
    out
}

/// An uncompressed 8-bit gray TIFF declaring `side`×`side`.
pub fn tiff(side: u32) -> Vec<u8> {
    let mut t = b"II*\0".to_vec();
    t.extend(8u32.to_le_bytes());
    let entries: [(u16, u16, u32); 8] = [
        (256, 4, side),
        (257, 4, side),
        (258, 3, 8),
        (259, 3, 1),
        (262, 3, 1),
        (273, 4, 0),
        (278, 4, side),
        (279, 4, u32::MAX),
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
    t.extend(0u32.to_le_bytes());
    t
}

/// An SVG declaring `w`×`h` user units (GPUI's resvg would draw it; the gate refuses SVG).
pub fn svg(w: u32, h: u32) -> Vec<u8> {
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}"><rect width="{w}" height="{h}" fill="red"/></svg>"#).into_bytes()
}

/// A real `side`×`side` image in `format`, encoded by `image`.
pub fn real(format: image::ImageFormat, side: u32) -> Vec<u8> {
    let img = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
        side,
        side,
        image::Rgba([10, 120, 200, 255]),
    ));
    let img = match format {
        image::ImageFormat::Jpeg | image::ImageFormat::Bmp => {
            image::DynamicImage::ImageRgb8(img.to_rgb8())
        }
        _ => img,
    };
    let mut out = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut out), format)
        .expect("encodes");
    out
}

/// An SVG whose one `<image>` is a `data:` PNG declaring `side`×`side`: resvg decodes the inner image itself.
pub fn svg_wrapping_png(side: u32) -> Vec<u8> {
    use base64::Engine as _;
    let png = base64::engine::general_purpose::STANDARD.encode(png(side, side));
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><image width="10" height="10" href="data:image/png;base64,{png}"/></svg>"#).into_bytes()
}
