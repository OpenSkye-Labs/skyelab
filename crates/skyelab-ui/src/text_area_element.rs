//! Draws a multi-line text input: each paragraph wrapped into rows (`text_wrap`), the selection row by row, the
//! composition underline and the caret, scrolled so the caret shows. Its height follows the rows between the
//! field's minimum and maximum. Inline tokens are elements its renderer draws, measured first and wrapped as one
//! unit (`text_area_tokens`). It never notifies from layout or paint.

use super::ActiveTheme as _;
use super::control_colors::{FieldColors, field_colors};
use super::text_area::{Lines, Piece, RIGHT_MARGIN, Row};
use super::text_area_tokens::{Chips, measure_chips, place_chips};
use super::text_input::TextInput;
use super::text_wrap::wrap;
use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Element, ElementId, ElementInputHandler, Entity, Font,
    GlobalElementId, Hsla, InspectorElementId, LayoutId, PathBuilder, Pixels, SharedString, Style,
    TextAlign, TextRun, UnderlineStyle, Window, fill, point, px, relative, size,
};
use std::ops::Range;

const CARET_WIDTH: Pixels = px(1.);

/// The text's color: the placeholder's while empty, the disabled field's dim ink while disabled (not while
/// read-only), never a fade.
/// `off`: the disabled colors (`field_colors(framed, true, ..)`).
pub(super) fn text_color(input: &TextInput, text: Hsla, muted: Hsla, off: &FieldColors) -> Hsla {
    let empty = input.buffer.text().is_empty();
    match (input.is_disabled(), empty) {
        (true, true) => off.placeholder,
        (true, false) => off.text,
        (false, true) => muted,
        (false, false) => text,
    }
}

pub(super) fn shape(
    text: &str,
    font_size: Pixels,
    runs: &[TextRun],
    window: &mut Window,
) -> gpui::ShapedLine {
    let s: SharedString = text.to_owned().into();
    window.text_system().shape_line(s, font_size, runs, None)
}

pub(super) fn plain(len: usize, font: &Font) -> TextRun {
    TextRun {
        len,
        font: font.clone(),
        color: Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

/// The rows of `text` at `width`: each paragraph's wrapped ranges (bytes of `text`) and continuation indent. A chip
/// takes its measured width (at most the row's) and is never split.
fn rows_of(
    text: &str,
    width: Pixels,
    font: &Font,
    font_size: Pixels,
    chips: &Chips,
    window: &mut Window,
) -> Vec<(Range<usize>, Pixels)> {
    let mut out = Vec::new();
    let mut start = 0;
    for para in text.split('\n') {
        let local: Vec<(Range<usize>, Pixels)> = chips
            .iter()
            .filter(|(r, _)| r.start >= start && r.end <= start + para.len())
            .map(|(r, w)| (r.start - start..r.end - start, (*w).min(width)))
            .collect();
        let measure = |r: Range<usize>, window: &mut Window| {
            let mut total = px(0.);
            let mut at = r.start;
            for (c, w) in local
                .iter()
                .filter(|(c, _)| c.start >= r.start && c.end <= r.end)
            {
                if at < c.start {
                    total += shape(
                        &para[at..c.start],
                        font_size,
                        &[plain(c.start - at, font)],
                        window,
                    )
                    .width;
                }
                total += *w;
                at = c.end;
            }
            if at < r.end {
                total += shape(
                    &para[at..r.end],
                    font_size,
                    &[plain(r.end - at, font)],
                    window,
                )
                .width;
            }
            total
        };
        let atomic: Vec<Range<usize>> = local.iter().map(|(r, _)| r.clone()).collect();
        let wrapped = wrap(para, width, &atomic, |r| measure(r, window));
        let indent = if wrapped.rows.len() > 1 && wrapped.indent > 0 {
            measure(0..wrapped.indent, window)
        } else {
            px(0.)
        };
        for (i, r) in wrapped.rows.into_iter().enumerate() {
            let x = if i == 0 { px(0.) } else { indent };
            out.push((start + r.start..start + r.end, x));
        }
        start += para.len() + 1;
    }
    out
}

pub(super) struct TextAreaElement {
    input: Entity<TextInput>,
}

impl TextAreaElement {
    pub(super) fn new(input: Entity<TextInput>) -> Self {
        Self { input }
    }
}

impl Element for TextAreaElement {
    /// Each token's bytes and natural width.
    type RequestLayoutState = Chips;
    /// The tokens' elements, placed.
    type PrepaintState = Vec<AnyElement>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Chips) {
        let style = window.text_style();
        let (font, font_size) = (style.font(), style.font_size.to_pixels(window.rem_size()));
        let line_height = window.line_height();
        let scale = window.scale_factor();
        let chips = measure_chips(&self.input, line_height, window, cx);
        let input = self.input.clone();
        let measured = chips.clone();
        let mut layout = Style::default();
        layout.size.width = relative(1.).into();
        let id = window.request_measured_layout(layout, move |known, available, window, cx| {
            let width = known.width.or(match available.width {
                AvailableSpace::Definite(w) => Some(w),
                _ => None,
            });
            // Sized to its content, it asks for no width and wraps nowhere: each paragraph on one row.
            let wrap = width.unwrap_or(px(f32::MAX / 2.));
            let (text, area_rows) = {
                let i = input.read(cx);
                let a = i
                    .area
                    .as_ref()
                    .expect("a text area element draws a multi-line input");
                (i.buffer.text().to_owned(), (a.min_rows, a.max_rows))
            };
            let rows = rows_of(
                &text,
                wrap - RIGHT_MARGIN,
                &font,
                font_size,
                &measured,
                window,
            )
            .len();
            let rows = rows.clamp(area_rows.0, area_rows.1);
            // Whole device pixels, or the box snaps shorter than its rows at fractional scales.
            let height = ((line_height * rows as f32 * scale).ceil()) / scale;
            size(width.unwrap_or_default(), height)
        });
        (id, chips)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        chips: &mut Chips,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<AnyElement> {
        let muted = cx.theme().muted_foreground;
        let off = field_colors(self.input.read(cx).frame.framed, true, cx.theme());
        let style = window.text_style();
        let (font, font_size) = (style.font(), style.font_size.to_pixels(window.rem_size()));
        let line_height = window.line_height();
        let row_width = bounds.size.width - RIGHT_MARGIN;
        self.input.update(cx, |input, _| {
            let shows_caret = input.focus.is_focused(window) && !input.is_disabled();
            let text = input.buffer.text().to_owned();
            let empty = text.is_empty();
            let color = text_color(input, style.color, muted, &off);
            let shown: String = if empty {
                input.placeholder.to_string()
            } else {
                text.clone()
            };
            let ranges: Vec<(Range<usize>, Pixels)> = if empty {
                let mut start = 0;
                shown
                    .split('\n')
                    .map(|l| {
                        let r = start..start + l.len();
                        start += l.len() + 1;
                        (r, px(0.))
                    })
                    .collect()
            } else {
                rows_of(&shown, row_width, &font, font_size, chips, window)
            };
            let marked = input.buffer.marked().unwrap_or(0..0);
            let text_piece = |range: Range<usize>, x: Pixels, window: &mut Window| {
                let piece = |from: usize, to: usize, underline: bool| TextRun {
                    len: to.saturating_sub(from),
                    font: font.clone(),
                    color,
                    background_color: None,
                    underline: underline.then_some(UnderlineStyle {
                        thickness: px(1.),
                        color: Some(color),
                        wavy: false,
                    }),
                    strikethrough: None,
                };
                let (m0, m1) = (
                    marked.start.clamp(range.start, range.end),
                    marked.end.clamp(range.start, range.end),
                );
                let runs: Vec<_> = [
                    piece(range.start, m0, false),
                    piece(m0, m1, true),
                    piece(m1, range.end, false),
                ]
                .into_iter()
                .filter(|r| r.len > 0)
                .collect();
                let line = shape(&shown[range.clone()], font_size, &runs, window);
                let range = if empty { 0..0 } else { range };
                Piece {
                    range,
                    x,
                    width: line.width,
                    line: Some(line),
                    tab: false,
                }
            };
            let rows: Vec<Row> = ranges
                .into_iter()
                .map(|(range, x)| {
                    let mut pieces = Vec::new();
                    let (mut at, mut px_at) = (range.start, px(0.));
                    let inside = chips
                        .iter()
                        .filter(|(c, _)| !empty && c.start >= range.start && c.end <= range.end);
                    for (c, w) in inside.map(|(c, w)| (c.clone(), *w)) {
                        if at < c.start {
                            let p = text_piece(at..c.start, px_at, window);
                            px_at += p.width;
                            pieces.push(p);
                        }
                        let width = w.min(row_width);
                        pieces.push(Piece {
                            range: c.clone(),
                            x: px_at,
                            width,
                            line: None,
                            tab: false,
                        });
                        px_at += width;
                        at = c.end;
                    }
                    if at < range.end || pieces.is_empty() {
                        pieces.push(text_piece(at..range.end, px_at, window));
                    }
                    Row {
                        range: if empty { 0..0 } else { range },
                        x,
                        pieces,
                    }
                })
                .collect();
            let area = input
                .area
                .as_mut()
                .expect("a text area element draws a multi-line input");
            let total = rows.len();
            let mut lines = Lines {
                version: input.buffer.version(),
                empty,
                rows,
                first: 0,
                total,
                bounds,
                line_height,
                scroll_y: px(0.),
                caret: None,
                line_break: line_height / 4.,
            };
            // The scrollbar covers the padded box, as the old kit's did: the padding above, below and to the right.
            let (pad_x, pad_y) = super::text_input::area_padding(input.frame.size);
            let viewport = Bounds::new(
                point(bounds.left(), bounds.top() - pad_y),
                size(bounds.size.width + pad_x, bounds.size.height + pad_y * 2.),
            );
            area.scroll
                .update(viewport, bounds.size.height, lines.content_height());
            // A move or an edit since the last frame brings the caret into view.
            let head = input.buffer.head();
            let selection = (input.buffer.anchor(), head);
            if input.revealed.replace(selection) != Some(selection) {
                let r = lines.row_of(head, area.line_end);
                let top = line_height * r as f32;
                let y = area.scroll.y();
                if top < y {
                    area.scroll.set_y(top);
                } else if top + line_height > y + bounds.size.height {
                    area.scroll.set_y(top + line_height - bounds.size.height);
                }
            }
            area.scroll.set_y(area.scroll.y());
            lines.scroll_y = area.scroll.y();
            if shows_caret {
                let at = lines.place(head, area.line_end);
                let height = line_height * 0.85;
                let top = at.y + (line_height - height) / 2.;
                lines.caret = Some(Bounds::new(point(at.x, top), size(CARET_WIDTH, height)));
            }
            area.lines = Some(lines);
        });
        place_chips(&self.input, row_width, window, cx)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Chips,
        placed: &mut Vec<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (selection_color, caret_color) = (cx.theme().selection, cx.theme().caret);
        let focus = self.input.read(cx).focus.clone();
        window.handle_input(
            &focus,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        super::text_input_element::listen_to_drag(&self.input, window);
        self.input.update(cx, |input, _| {
            let caret = input.area.as_ref().and_then(|a| a.lines.as_ref()?.caret);
            if std::mem::replace(&mut input.ime_anchor, caret) != caret && caret.is_some() {
                window.invalidate_character_coordinates();
            }
        });
        let input = self.input.read(cx);
        let Some(lines) = input.area.as_ref().and_then(|a| a.lines.as_ref()) else {
            return;
        };
        let active = window.is_window_active();
        let selected = input.buffer.range();
        let shows_selection = focus.is_focused(window) || input.menu.is_some();
        if active && shows_selection && !selected.is_empty() && input.buffer.marked().is_none() {
            for b in lines.row_boxes(&selected) {
                let mut path = PathBuilder::fill();
                path.move_to(b.origin);
                for corner in [b.top_right(), b.bottom_right(), b.bottom_left()] {
                    path.line_to(corner);
                }
                path.close();
                if let Ok(path) = path.build() {
                    window.paint_path(path, selection_color);
                }
            }
        }
        let first = (lines.scroll_y / lines.line_height).floor().max(0.) as usize;
        let line_height = lines.line_height;
        let shown: Vec<_> = (lines.rows.iter().enumerate())
            .skip(first)
            .take(lines.page() + 2)
            .flat_map(|(r, row)| {
                let top = bounds.top() - lines.scroll_y + line_height * r as f32;
                row.pieces.iter().filter_map(move |p| {
                    let line = p.line.clone()?;
                    Some((point(bounds.left() + row.x + p.x, top), line))
                })
            })
            .collect();
        let caret = lines.caret.filter(|_| active && input.blink.visible);
        for (origin, line) in shown {
            _ = line.paint(origin, line_height, TextAlign::Left, None, window, cx);
        }
        for chip in placed {
            chip.paint(window, cx);
        }
        if let Some(mut caret) = caret {
            let scale = window.scale_factor();
            caret.origin.x = (caret.origin.x * scale).round() / scale;
            window.paint_quad(fill(caret, caret_color));
        }
    }
}
