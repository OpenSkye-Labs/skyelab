//! Color math the theme needs beyond GPUI's own `Hsla` methods.

use gpui::{Hsla, Rgba};

/// `fg` painted over an opaque `bg`, as the screen shows it.
pub(crate) fn over(fg: Hsla, bg: Hsla) -> Hsla {
    let (f, b) = (Rgba::from(fg), Rgba::from(bg));
    let a = f.a;
    Rgba {
        r: f.r * a + b.r * (1. - a),
        g: f.g * a + b.g * (1. - a),
        b: f.b * a + b.b * (1. - a),
        a: 1.,
    }
    .into()
}

/// `self` mixed toward `other` in Oklab with premultiplied alpha, as CSS `color-mix(in oklab, ..)`: `factor` 1 is
/// `color`, 0 is `other`.
pub fn mix_oklab(color: Hsla, other: Hsla, factor: f32) -> Hsla {
    let factor = factor.clamp(0., 1.);
    let inv = 1. - factor;
    let alpha = color.a * factor + other.a * inv;
    if alpha == 0. {
        return Hsla::default();
    }
    let (l1, a1, b1) = to_oklab(color.to_rgb());
    let (l2, a2, b2) = to_oklab(other.to_rgb());
    let mix = |x1: f32, x2: f32| (x1 * color.a * factor + x2 * other.a * inv) / alpha;
    let mut rgb = from_oklab(mix(l1, l2), mix(a1, a2), mix(b1, b2));
    rgb.a = alpha;
    rgb.into()
}

/// How colorful `c` is (Oklch chroma of its opaque color): about 0 for greys, 0.1 and more for an accent.
#[cfg(test)]
pub(crate) fn chroma(c: Hsla) -> f32 {
    let (_, a, b) = to_oklab(c.to_rgb());
    a.hypot(b)
}

fn to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn from_linear(c: f32) -> f32 {
    if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1. / 2.4) - 0.055
    }
}

fn to_oklab(rgb: Rgba) -> (f32, f32, f32) {
    let (r, g, b) = (to_linear(rgb.r), to_linear(rgb.g), to_linear(rgb.b));
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    (
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    )
}

fn from_oklab(l: f32, a: f32, b: f32) -> Rgba {
    let cube = |x: f32| x * x * x;
    let l_ = cube(l + 0.396_337_78 * a + 0.215_803_76 * b);
    let m_ = cube(l - 0.105_561_346 * a - 0.063_854_17 * b);
    let s_ = cube(l - 0.089_484_18 * a - 1.291_485_5 * b);
    let channel = |c: f32| from_linear(c).clamp(0., 1.);
    Rgba {
        r: channel(4.076_741_7 * l_ - 3.307_711_6 * m_ + 0.230_969_94 * s_),
        g: channel(-1.268_438 * l_ + 2.609_757_4 * m_ - 0.341_319_38 * s_),
        b: channel(-0.0041960863 * l_ - 0.703_418_6 * m_ + 1.707_614_7 * s_),
        a: 1.,
    }
}
