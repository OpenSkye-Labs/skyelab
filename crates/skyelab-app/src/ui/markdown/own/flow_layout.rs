//! Laying an inline flow's lines out, as the engine does: each piece shaped in its own size, a line as tall as a body
//! line or its tallest piece (a body strut sets its baseline), text pieces given equal leading so their glyphs sit on
//! the line's baseline, images centered on the body line, and an inline code box around the chip's capital height.

use super::flow::Item;
use super::text::{Run, text_runs};
use super::wrap::{Items, inset, line_ranges, shape, slice};
use gpui::{
    Bounds, Hsla, Pixels, ShapedLine, SharedString, Size, TextRun, TextStyle, Window, point, size,
};
use std::ops::Range;

/// One positioned piece, relative to the flow.
pub(super) enum Fragment {
    Text {
        item: usize,
        origin: gpui::Point<Pixels>,
        size: Size<Pixels>,
        /// Where the piece is in its item's text.
        range: Range<usize>,
        font_size: Pixels,
        text: SharedString,
        runs: Vec<(Range<usize>, Run)>,
        /// The inline code box and its color, relative to the flow.
        code_box: Option<(Bounds<Pixels>, Option<Hsla>)>,
    },
    Image {
        item: usize,
        origin: gpui::Point<Pixels>,
        size: Size<Pixels>,
    },
}

#[derive(Default)]
pub(super) struct Layout {
    pub fragments: Vec<Fragment>,
    pub size: Size<Pixels>,
    pub wrap: Option<Pixels>,
}

/// A piece before its line is known: its glyph box, baseline, and what it draws.
struct Piece {
    item: usize,
    size: Size<Pixels>,
    baseline: Pixels,
    /// A text piece's draw; none for an image.
    kind: Option<TextPiece>,
}

struct TextPiece {
    range: Range<usize>,
    font_size: Pixels,
    text: SharedString,
    runs: Vec<(Range<usize>, Run)>,
    chip: Option<(Bounds<Pixels>, Option<Hsla>)>,
}

/// Where GPUI's text painting puts a shaped line's baseline in a box `line_height` tall: centered.
fn centered_baseline(line: &ShapedLine, line_height: Pixels) -> Pixels {
    (line_height - line.ascent - line.descent) / 2. + line.ascent
}

/// The rounded box behind a chip, relative to its piece: centered on the capital height, the descender room shared
/// above and below. Takes the background out of `runs`, so the text doesn't paint it again at full line height.
fn code_box(
    line: &ShapedLine,
    text_runs: &[TextRun],
    font_size: Pixels,
    runs: &mut [(Range<usize>, Run)],
    width: Pixels,
    baseline: Pixels,
    window: &Window,
) -> (Bounds<Pixels>, Option<Hsla>) {
    let ts = window.text_system();
    let cap = text_runs
        .iter()
        .map(|r| ts.cap_height(ts.resolve_font(&r.font), font_size))
        .fold(Pixels::ZERO, Pixels::max);
    let pad = font_size * 0.125 + line.descent / 2.;
    let color = runs.iter().find_map(|(_, r)| r.style.background_color);
    for (_, run) in runs.iter_mut() {
        run.style.background_color = None;
    }
    let bounds = Bounds::new(
        point(Pixels::ZERO, baseline - cap - pad),
        size(width, cap + pad * 2.),
    );
    (bounds, color)
}

/// The flow at `wrap` (none: unwrapped), its images at `images`.
pub(super) fn layout(
    flow: &[Item],
    images: &[Option<Size<Pixels>>],
    style: &TextStyle,
    wrap: Option<Pixels>,
    window: &Window,
) -> Layout {
    let rem = window.rem_size();
    let line_height = window.pixel_snap(style.line_height.to_pixels(style.font_size, rem));
    let font_size = style.font_size.to_pixels(rem);
    let items = Items::new(flow, font_size);
    if items.len() == 0 {
        return Layout::default();
    }
    let images: Vec<Option<Size<Pixels>>> = images
        .iter()
        .map(|s| {
            s.map(|mut s| {
                if let Some(wrap) = wrap
                    && s.width > wrap
                {
                    s.height *= wrap / s.width;
                    s.width = wrap;
                }
                s
            })
        })
        .collect();
    let body = shape(" ", font_size, &text_runs(1, style, &[]), window);
    let body_baseline = centered_baseline(&body, line_height);
    let over_above = (body.ascent - body_baseline).max(Pixels::ZERO);
    let over_below = (body.descent - (line_height - body_baseline)).max(Pixels::ZERO);
    let (mut fragments, mut max_width, mut y) = (Vec::new(), Pixels::ZERO, Pixels::ZERO);
    for line in line_ranges(&items, &images, style, wrap, window) {
        let (mut pieces, mut width) = (Vec::new(), Pixels::ZERO);
        let (mut ascent, mut descent) = (body_baseline, line_height - body_baseline);
        for (ix, item, range) in items.over(&line) {
            match item {
                Item::Text(t) => {
                    let local = line.start.max(range.start) - range.start
                        ..line.end.min(range.end) - range.start;
                    for (seg, scale) in items.segments(ix, local.clone()) {
                        let text = &t.text[seg.clone()];
                        let mut runs = slice(&t.runs, seg.start, seg.end);
                        let shaping = text_runs(text.len(), style, &runs);
                        let size_px = font_size * scale;
                        let shaped = shape(text, size_px, &shaping, window);
                        let side = inset(&runs);
                        let piece_width = shaped.width() + side * 2.;
                        let glyphs = size(piece_width, shaped.ascent + shaped.descent);
                        let baseline = shaped.ascent;
                        let chip = runs.iter().any(|(_, r)| r.code).then(|| {
                            code_box(
                                &shaped,
                                &shaping,
                                size_px,
                                &mut runs,
                                glyphs.width,
                                baseline,
                                window,
                            )
                        });
                        ascent = ascent.max(baseline - over_above);
                        descent = descent.max(glyphs.height - baseline - over_below);
                        let trailing = text.len() - text.trim_end_matches(' ').len();
                        width += if trailing > 0 && range.start + seg.end == line.end {
                            shaped.x_for_index(text.len() - trailing) + side * 2.
                        } else {
                            piece_width
                        };
                        pieces.push(Piece {
                            item: ix,
                            size: glyphs,
                            baseline,
                            kind: Some(TextPiece {
                                range: seg,
                                font_size: size_px,
                                text: text.to_owned().into(),
                                runs,
                                chip,
                            }),
                        });
                    }
                }
                Item::Image(_) => {
                    if line.start <= range.start && range.end <= line.end {
                        let s = images[ix].unwrap_or_default();
                        width += s.width;
                        let baseline = (s.height / 2. + body_baseline - line_height / 2.)
                            .max(Pixels::ZERO)
                            .min(s.height);
                        ascent = ascent.max(baseline);
                        descent = descent.max(s.height - baseline);
                        pieces.push(Piece {
                            item: ix,
                            size: s,
                            baseline,
                            kind: None,
                        });
                    }
                }
            }
        }
        let mut x = Pixels::ZERO;
        for mut piece in pieces {
            let leading = match piece.kind {
                Some(_) => (ascent - piece.baseline)
                    .min(descent - (piece.size.height - piece.baseline))
                    .max(-piece.size.height / 2.),
                None => Pixels::ZERO,
            };
            piece.size.height += leading * 2.;
            piece.baseline += leading;
            let origin = point(x, y + ascent - piece.baseline);
            x += piece.size.width;
            fragments.push(match piece.kind {
                Some(TextPiece {
                    range,
                    font_size,
                    text,
                    runs,
                    chip,
                }) => Fragment::Text {
                    item: piece.item,
                    origin,
                    size: piece.size,
                    range,
                    font_size,
                    text,
                    runs,
                    code_box: chip.map(|(b, c)| {
                        (
                            Bounds::new(b.origin + origin + point(Pixels::ZERO, leading), b.size),
                            c,
                        )
                    }),
                },
                None => Fragment::Image {
                    item: piece.item,
                    origin,
                    size: piece.size,
                },
            });
        }
        max_width = max_width.max(width);
        y += ascent + descent;
    }
    Layout {
        fragments,
        size: size(max_width, y),
        wrap,
    }
}
