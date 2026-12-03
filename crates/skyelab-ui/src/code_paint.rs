//! What a code editor's frame draws besides its rows, and the painting: the gutter's fill, indent guides (one per
//! level at a line's first row; an empty line keeps the ones above it), line numbers, find matches (all in a faded
//! selection color, the current one in the selection color too), the selection, the text and the caret.

use super::code_editor::Code;
use super::code_element::{FOLD_LANE, NUMBER_GAP, TAB_SIZE, next_stop};
use super::text_area::{Lines, Piece};
use super::text_area_element::{plain, shape};
use super::text_edit::Buffer;
use super::{HighlightTheme, TextInput, Theme};
use gpui::{
    App, Bounds, Entity, Font, Hsla, PathBuilder, Pixels, Point, ShapedLine, TextAlign, TextRun,
    UnderlineStyle, Window, fill, point, px, size,
};
use std::ops::Range;

/// How rows are drawn: the code font, its color, the theme's colors and the tab stop width.
pub(super) struct RowStyle<'a> {
    pub font: &'a Font,
    pub size: Pixels,
    pub color: Hsla,
    pub theme: &'a Theme,
    pub stop: Pixels,
}

/// The frame being laid out: the editor's box, the rows in view and the caret's line.
pub(super) struct Frame {
    pub bounds: Bounds<Pixels>,
    pub view: Range<usize>,
    pub active: usize,
}

#[derive(Default)]
pub(super) struct Painted {
    /// The line numbers' column, filled as the old kit's editor filled it.
    gutter_fill: (Bounds<Pixels>, Hsla),
    guides: Vec<Bounds<Pixels>>,
    guide_color: Hsla,
    numbers: Vec<(Point<Pixels>, ShapedLine)>,
    matches: Vec<(Bounds<Pixels>, bool)>,
    /// The line a link opened, across the text's width, and its color.
    flash: Option<(Bounds<Pixels>, Hsla)>,
    /// Every selection's row boxes.
    pub fills: Vec<Bounds<Pixels>>,
    /// The primary's caret is `Lines::caret`.
    pub extra_carets: Vec<Bounds<Pixels>>,
    pub gutter: super::code_gutter::Gutter,
}

impl Painted {
    #[cfg(test)]
    pub fn flash_band(&self) -> Option<(Bounds<Pixels>, Hsla)> {
        self.flash
    }
}

/// Columns of leading whitespace, a tab to the next multiple of the tab size.
fn indent_count(line: &str) -> usize {
    let mut n = 0;
    for c in line.chars() {
        match c {
            '\t' => n += TAB_SIZE - n % TAB_SIZE,
            ' ' => n += 1,
            _ => break,
        }
    }
    n
}

/// The runs for the bytes `at` of the text: the spans' colors (byte ranges of the row) and the composition's underline.
fn runs(
    at: Range<usize>,
    row_start: usize,
    spans: &[(Range<usize>, &'static str)],
    marked: &Range<usize>,
    style: &RowStyle,
) -> Vec<TextRun> {
    let (font, color, highlight): (&Font, Hsla, &HighlightTheme) =
        (style.font, style.color, &style.theme.highlight_theme);
    let mut cuts = vec![at.start, at.end];
    for (r, _) in spans {
        cuts.extend([row_start + r.start, row_start + r.end]);
    }
    cuts.extend([marked.start, marked.end]);
    cuts.retain(|c| at.start <= *c && *c <= at.end);
    cuts.sort_unstable();
    cuts.dedup();
    cuts.windows(2)
        .map(|w| {
            let (a, b) = (w[0], w[1]);
            let style = spans
                .iter()
                .find(|(r, _)| row_start + r.start <= a && b <= row_start + r.end)
                .and_then(|(_, n)| highlight.style(n));
            let mut f = font.clone();
            let mut c = color;
            if let Some(s) = style {
                c = s.color.unwrap_or(color);
                f.weight = s.font_weight.unwrap_or(f.weight);
                f.style = s.font_style.unwrap_or(f.style);
            }
            let underline = (marked.start <= a && b <= marked.end && !marked.is_empty()).then_some(
                UnderlineStyle {
                    thickness: px(1.),
                    color: Some(c),
                    wavy: false,
                },
            );
            TextRun {
                color: c,
                underline,
                ..plain(b - a, &f)
            }
        })
        .collect()
}

/// A row's pieces: shaped text between its tabs, each tab widened to the next stop from the row's start.
pub(super) fn row_pieces(
    text: &str,
    range: Range<usize>,
    spans: &[(Range<usize>, &'static str)],
    marked: &Range<usize>,
    style: &RowStyle,
    window: &mut Window,
) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut x = px(0.);
    let mut at = range.start;
    let shaped = |from: usize, to: usize, x: &mut Pixels, window: &mut Window| {
        let runs = runs(from..to, range.start, spans, marked, style);
        let line = shape(&text[from..to], style.size, &runs, window);
        let piece = Piece {
            range: from..to,
            x: *x,
            width: line.width,
            line: Some(line),
            tab: false,
        };
        *x += piece.width;
        piece
    };
    for (i, _) in text[range.clone()].match_indices('\t') {
        let tab = range.start + i;
        if at < tab {
            pieces.push(shaped(at, tab, &mut x, window));
        }
        let width = next_stop(x, style.stop) - x;
        pieces.push(Piece {
            range: tab..tab + 1,
            x,
            width,
            line: None,
            tab: true,
        });
        x += width;
        at = tab + 1;
    }
    if at < range.end || pieces.is_empty() {
        pieces.push(shaped(at, range.end, &mut x, window));
    }
    pieces
}

/// The fills, guides, numbers and matches for rows `view` (those in view) of `lines`.
pub(super) fn layout_painted(
    code: &Code,
    lines: &Lines,
    frame: Frame,
    text: &str,
    style: &RowStyle,
    window: &mut Window,
) -> Painted {
    let Frame {
        bounds,
        view,
        active,
    } = frame;
    let (theme, font, stop) = (style.theme, style.font, style.stop);
    let lh = lines.line_height;
    let top = |r: usize| lines.bounds.top() - lines.scroll_y + lh * r as f32;
    // the old kit's `input_background()`: the input color faded in dark themes, the page's in light ones.
    let gutter_color = match theme.mode.is_dark() {
        true => super::color::mix_oklab(theme.input, gpui::transparent_black(), 0.3),
        false => theme.background,
    };
    let mut painted = Painted {
        gutter_fill: (
            Bounds::from_corners(bounds.origin, point(lines.bounds.left(), bounds.bottom())),
            gutter_color,
        ),
        guide_color: theme.border.opacity(0.85),
        ..Painted::default()
    };
    let map = &code.map;
    let numbers_right = lines.bounds.left() - FOLD_LANE - NUMBER_GAP;
    let mut last_indents: Vec<Pixels> = Vec::new();
    for r in view {
        let (line, k) = map.line_of_row(r);
        if k > 0 {
            continue;
        }
        let label = (line + 1).to_string();
        let color = if line == active {
            theme.foreground
        } else {
            theme.muted_foreground
        };
        let shaped = shape(
            &label,
            style.size,
            &[TextRun {
                color,
                ..plain(label.len(), font)
            }],
            window,
        );
        painted
            .numbers
            .push((point(numbers_right - shaped.width, top(r)), shaped));
        let start = map.line_start(line);
        let raw = text[start..].split('\n').next().unwrap_or_default();
        let indents = match raw.is_empty() {
            true => last_indents.clone(),
            false => (0..indent_count(raw))
                .step_by(TAB_SIZE)
                .map(|o| lines.bounds.left() + stop * (o / TAB_SIZE) as f32)
                .collect(),
        };
        painted.guides.extend(
            indents
                .iter()
                .map(|x| Bounds::new(point(*x, top(r)), size(px(1.), lh))),
        );
        last_indents = indents;
    }
    if let Some((line, _)) = &code.flash
        && *line < map.lines()
    {
        let first = map.row_of(map.line_start(*line));
        let rows = (first..map.total_rows())
            .take_while(|r| map.line_of_row(*r).0 == *line)
            .count()
            .max(1);
        let band = Bounds::from_corners(
            point(lines.bounds.left(), top(first)),
            point(bounds.right(), top(first + rows)),
        );
        // The selection's hue at a set strength: the theme's selection is faint (0.2), and a flash must catch the eye.
        painted.flash = Some((
            band,
            Hsla {
                a: 0.35,
                ..theme.selection
            },
        ));
    }
    let first = lines.row(lines.first).range.start;
    let last = lines.row(lines.last_built()).range.end;
    let matches = code.search.matches();
    let from = matches.partition_point(|m| m.end < first);
    for (i, m) in matches.iter().enumerate().skip(from) {
        if m.start > last {
            break;
        }
        let current = i == code.search.current;
        painted
            .matches
            .extend(lines.row_boxes(m).into_iter().map(|b| (b, current)));
    }
    painted
}

/// Each selection's row boxes, the primary's first, when the editor shows them (`shows`: focused or its menu open;
/// the window active, no composition).
pub(super) fn selection_fills(
    buffer: &Buffer,
    shows: bool,
    lines: &Lines,
    window: &Window,
) -> Vec<Vec<Bounds<Pixels>>> {
    if !(window.is_window_active() && shows && buffer.marked().is_none()) {
        return Vec::new();
    }
    (buffer.ranges().iter())
        .map(|r| lines.row_boxes(r))
        .filter(|boxes| !boxes.is_empty())
        .collect()
}

fn fill_path(b: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let mut path = PathBuilder::fill();
    path.move_to(b.origin);
    for corner in [b.top_right(), b.bottom_right(), b.bottom_left()] {
        path.line_to(corner);
    }
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

pub(super) fn paint(
    input: &Entity<TextInput>,
    bounds: Bounds<Pixels>,
    painted: &mut Painted,
    window: &mut Window,
    cx: &mut App,
) {
    use super::ActiveTheme as _;
    let (selection_color, caret_color) = (cx.theme().selection, cx.theme().caret);
    let active = window.is_window_active();
    let (texts, caret, lh) = {
        let input = input.read(cx);
        let Some(lines) = input.area.as_ref().and_then(|a| a.lines.as_ref()) else {
            return;
        };
        let lh = lines.line_height;
        let mut texts = Vec::new();
        for (i, row) in lines.rows.iter().enumerate() {
            let top = lines.bounds.top() - lines.scroll_y + lh * (lines.first + i) as f32;
            // Only the rows in view are drawn, as theirs: a row above the text box doesn't show in its padding.
            if top + lh <= lines.bounds.top() || top >= lines.bounds.bottom() {
                continue;
            }
            texts.extend(row.pieces.iter().filter_map(|p| {
                let at = point(lines.bounds.left() + row.x + p.x, top);
                Some((at, p.line.clone()?))
            }));
        }
        let caret = lines.caret.filter(|_| active && input.blink.visible);
        (texts, caret, lh)
    };
    let extra_carets: &[Bounds<Pixels>] = match caret {
        Some(_) => &painted.extra_carets,
        None => &[],
    };
    window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
        // A 1 px stroke centered on each guide's x, as the old kit's editor draws them.
        let mut guides = PathBuilder::stroke(px(1.));
        for g in &painted.guides {
            guides.move_to(g.origin);
            guides.line_to(point(g.origin.x, g.bottom()));
        }
        // Clipped to the text, right of the gutter: a guide at the text's edge shows half, as theirs.
        let (gutter, gutter_color) = painted.gutter_fill;
        let text = Bounds::from_corners(point(gutter.right(), bounds.top()), bounds.bottom_right());
        if !painted.guides.is_empty()
            && let Ok(path) = guides.build()
        {
            window.with_content_mask(Some(gpui::ContentMask { bounds: text }), |window| {
                window.paint_path(path, painted.guide_color)
            });
        }
        window.paint_quad(fill(gutter, gutter_color));
        // Matches and selections are clipped to the text too, as theirs: an edge at the gutter doesn't bleed into it.
        window.with_content_mask(Some(gpui::ContentMask { bounds: text }), |window| {
            if let Some((band, color)) = painted.flash {
                window.paint_quad(fill(band, color));
            }
            if active {
                let faded = Hsla {
                    s: 0.1,
                    ..selection_color
                };
                for (b, current) in &painted.matches {
                    fill_path(*b, faded, window);
                    if *current {
                        fill_path(*b, selection_color, window);
                    }
                }
            }
            for b in &painted.fills {
                fill_path(*b, selection_color, window);
            }
        });
        for (at, line) in texts.iter().chain(&painted.numbers) {
            _ = line.paint(*at, lh, TextAlign::Left, None, window, cx);
        }
        let scale = window.scale_factor();
        for mut caret in caret.into_iter().chain(extra_carets.iter().copied()) {
            caret.origin.x = (caret.origin.x * scale).round() / scale;
            window.paint_quad(fill(caret, caret_color));
        }
    });
}
