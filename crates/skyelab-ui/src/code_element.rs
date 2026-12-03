//! Draws a code-mode [`TextInput`]: only the rows in view and a page above and below, beside a gutter of line
//! numbers (the caret's in the text color), with indent guides, syntax colors, find matches,
//! the selection and the caret. Sizes are the old kit's code editor's: 8 px above and below, 6 px left, 10 right,
//! at least three digits, a 6 px gap and an 18 px fold lane before the text. It never notifies from layout or paint.

use super::ActiveTheme as _;
use super::code_layout::Measure;
use super::code_paint::{Frame, Painted, RowStyle, layout_painted, row_pieces};
use super::text_area::{Lines, RIGHT_MARGIN, Row};
use super::text_area_element::plain;
use super::text_input::TextInput;
use gpui::{
    App, Bounds, Element, ElementId, ElementInputHandler, Entity, Font, GlobalElementId,
    InspectorElementId, LayoutId, Pixels, Style, Window, point, px, relative, size,
};
use std::ops::Range;

pub(super) const PAD_TOP: Pixels = px(8.);
/// The fewest rows of room below the last line.
const BOTTOM_ROWS: f32 = 3.;
const PAD_BOTTOM: Pixels = px(8.);
const PAD_LEFT: Pixels = px(6.);
const PAD_RIGHT: Pixels = px(10.);
pub(super) const NUMBER_GAP: Pixels = px(6.);
pub(super) const FOLD_LANE: Pixels = px(18.);
const MIN_DIGITS: usize = 3;
const CARET_WIDTH: Pixels = px(1.);
pub(super) const TAB_SIZE: usize = 2;

/// The next tab stop after `x`, stops `stop` apart.
pub(super) fn next_stop(x: Pixels, stop: Pixels) -> Pixels {
    if stop <= px(0.) {
        return x;
    }
    stop * ((x / stop).floor() + 1.)
}

/// The advance of each printable ASCII character in a font, and the one they all share in a monospace font.
#[derive(Clone)]
pub(super) struct Ascii {
    advances: [Pixels; 95],
    mono: Option<Pixels>,
}

impl Ascii {
    fn new(window: &Window, font_id: gpui::FontId, size: Pixels) -> Self {
        let mut advances = [px(0.); 95];
        for (b, a) in (0x20u8..0x7f).zip(advances.iter_mut()) {
            *a = window.text_system().layout_width(font_id, size, b as char);
        }
        let mono = advances
            .iter()
            .all(|a| *a == advances[0])
            .then_some(advances[0]);
        Self { advances, mono }
    }

    pub(super) fn space(&self) -> Pixels {
        self.advances[0]
    }
}

/// Widths by summing advances for printable ASCII (a monospace font's shaping adds them up), by shaping otherwise.
/// Each shape goes through a text system of its own, not the window's: the window's keeps each frame's layouts until
/// two frames later, so a load that shapes every line would leave one layout per line for the next frame (the first
/// scroll) to drop, and a reused view to carry forward (#73).
struct Widths<'a> {
    text_system: &'a std::sync::Arc<gpui::TextSystem>,
    font: &'a Font,
    size: Pixels,
    ascii: &'a Ascii,
    stop: Pixels,
}

impl Measure for Widths<'_> {
    fn width(&mut self, line: &str, range: Range<usize>) -> Pixels {
        let bytes = &line.as_bytes()[range.clone()];
        let printable = |b: &u8| (0x20..0x7f).contains(b);
        // shortcut: an ASCII control character other than a tab counts as one advance here (a mis-wrap at worst);
        // check them too if files with control characters wrap wrongly. `is_ascii` and `memchr` stay fast in
        // unoptimized builds, a loop over the bytes here doesn't.
        if let Some(adv) = self.ascii.mono
            && bytes.is_ascii()
            && memchr::memchr(b'\t', bytes).is_none()
        {
            return adv * bytes.len() as f32;
        }
        let mut x = px(0.);
        for (i, seg) in line[range].split('\t').enumerate() {
            if i > 0 {
                x = next_stop(x, self.stop);
            }
            if self.ascii.mono.is_some() && seg.bytes().all(|b| printable(&b)) {
                x += seg
                    .bytes()
                    .map(|b| self.ascii.advances[(b - 0x20) as usize])
                    .sum::<Pixels>();
            } else if !seg.is_empty() {
                let runs = [plain(seg.len(), self.font)];
                let shaper = gpui::WindowTextSystem::new(self.text_system.clone());
                x += shaper.layout_line(seg, self.size, &runs, None).width;
            }
        }
        x
    }
}

pub(super) struct CodeElement {
    input: Entity<TextInput>,
}

impl CodeElement {
    pub(super) fn new(input: Entity<TextInput>) -> Self {
        Self { input }
    }
}

impl Element for CodeElement {
    type RequestLayoutState = ();
    type PrepaintState = Painted;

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
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Painted {
        let style = window.text_style();
        let (font, font_size) = (style.font(), style.font_size.to_pixels(window.rem_size()));
        let line_height = window.line_height();
        let font_id = window.text_system().resolve_font(&font);
        let digit = ('0'..='9')
            .map(|d| window.text_system().layout_width(font_id, font_size, d))
            .fold(px(0.), Pixels::max);
        let stop = window.text_system().layout_width(font_id, font_size, ' ') * TAB_SIZE as f32;
        let theme = cx.theme().clone();
        let (still, now) = (
            !super::scroll_bounce::BOUNCES || cx.reduce_motion(),
            cx.background_executor().now(),
        );
        let mut painted = self.input.update(cx, |input, cx| {
            let Some(mut code) = input.code.take() else {
                return Painted::default();
            };
            let force = code.font.as_ref() != Some(&(font.clone(), font_size));
            if force || code.ascii.is_none() {
                code.ascii = Some(Ascii::new(window, font_id, font_size));
                code.font = Some((font.clone(), font_size));
            }
            let ascii = code.ascii.clone().expect("measured just now");
            let digits = |lines: usize| lines.max(1).to_string().len().max(MIN_DIGITS);
            let mut shown_digits = digits(code.map.lines_of(&input.buffer));
            let text_box = loop {
                let left =
                    bounds.left() + PAD_LEFT + digit * shown_digits as f32 + NUMBER_GAP + FOLD_LANE;
                let text_box = Bounds::from_corners(
                    point(left, bounds.top() + PAD_TOP),
                    point(bounds.right() - PAD_RIGHT, bounds.bottom() - PAD_BOTTOM),
                );
                let mut widths = Widths {
                    text_system: cx.text_system(),
                    font: &font,
                    size: font_size,
                    ascii: &ascii,
                    stop,
                };
                let wrap = (text_box.size.width - RIGHT_MARGIN).max(px(1.));
                code.map.sync(&input.buffer, wrap, force, &mut widths);
                match digits(code.map.lines()) {
                    d if d == shown_digits => break text_box,
                    d => shown_digits = d,
                }
            };
            let hidden =
                super::code_fold::hidden_lines(&code.folds.folded, |b| code.map.line_of(b));
            code.map.set_hidden(hidden);
            let total = code.map.total_rows();
            let area = input.area.as_mut().expect("a code editor is multi-line");
            let shown = text_box.size.height.max(line_height);
            // Room below the last line, as the old kit's code editor: half the box, at least three rows.
            let room = (shown / 2.).max(line_height * BOTTOM_ROWS);
            area.scroll
                .update(bounds, shown, line_height * total as f32 + room);
            if still || !area.scroll.overflows() {
                code.overscroll.reset();
            } else if code.overscroll.step(now) {
                window.request_animation_frame();
            }
            let stretch = px(code.overscroll.offset());
            let head = input.buffer.head();
            let selection = (input.buffer.anchor(), head);
            let caret_row = {
                let r = code.map.row_of(head);
                let (line, k) = code.map.line_of_row(r);
                let start = code.map.line_start(line) + code.map.wrap(line).row(k).start;
                if area.line_end && k > 0 && start == head {
                    r - 1
                } else {
                    r
                }
            };
            let reveal = |area: &mut super::text_area::Area, row: usize| {
                let (top, y) = (line_height * row as f32, area.scroll.y());
                if top < y {
                    area.scroll.set_y(top);
                } else if top + line_height > y + shown {
                    area.scroll.set_y(top + line_height - shown);
                }
            };
            if input.revealed.replace(selection) != Some(selection) {
                reveal(area, caret_row);
            }
            if let Some(at) = code.reveal.take() {
                reveal(area, code.map.row_of(at));
            }
            if let Some(at) = code.jump.take() {
                let top = line_height * code.map.row_of(at) as f32;
                area.scroll.set_y((top - shown / 3.).max(Pixels::ZERO));
            }
            area.scroll.set_y(area.scroll.y());
            let scroll_y = area.scroll.y();
            let page = (shown / line_height) as usize;
            let in_view = (scroll_y / line_height).floor() as usize;
            let view_end = (((scroll_y + shown) / line_height).ceil() as usize).min(total);
            let built = in_view.saturating_sub(page + 1)..(view_end + page + 1).min(total);
            let text = input.buffer.text();
            let marked = input.buffer.marked().unwrap_or(0..0);
            let row_style = RowStyle {
                font: &font,
                size: font_size,
                color: style.color,
                theme: &theme,
                stop,
            };
            let rows: Vec<Row> = built
                .clone()
                .map(|r| {
                    let (line, k) = code.map.line_of_row(r);
                    let start = code.map.line_start(line);
                    let wrap = code.map.wrap(line);
                    let local = wrap.row(k);
                    let range = start + local.start..start + local.end;
                    let spans = code.syntax.spans_in(range.clone());
                    let pieces =
                        row_pieces(text, range.clone(), &spans, &marked, &row_style, window);
                    Row {
                        range,
                        x: if k > 0 { wrap.indent } else { px(0.) },
                        pieces,
                    }
                })
                .collect();
            let mut lines = Lines {
                version: input.buffer.version(),
                empty: text.is_empty(),
                rows,
                first: built.start,
                total,
                bounds: text_box,
                line_height,
                // Stretched text is drawn (and hit) that far from where it scrolled to.
                scroll_y: scroll_y - stretch,
                caret: None,
                // One space, as the old kit's code editor (`element.rs`, a selected newline's cell).
                line_break: ascii.space(),
            };
            if input.focus.is_focused(window) && !input.frame.disabled {
                let at = lines.place(head, area.line_end);
                let height = line_height * 0.85;
                let top = at.y + (line_height - height) / 2.;
                lines.caret = Some(Bounds::new(point(at.x, top), size(CARET_WIDTH, height)));
            }
            let first_line = code.map.line_of_row(built.start).0;
            let last_line = code.map.line_of_row(built.end.saturating_sub(1)).0;
            code.drawn = first_line..last_line + 1;
            // the old kit laid out one row past the last one in view, and moved to it by x.
            code.visible = in_view..view_end + 1;
            let view_line = code.map.line_of_row(in_view).0;
            code.view_start = code.map.line_start(view_line);
            let active = code.map.line_of(head);
            let frame = Frame {
                bounds,
                view: in_view..view_end,
                active,
            };
            let mut painted = layout_painted(&code, &lines, frame, text, &row_style, window);
            let shows = input.focus.is_focused(window) || input.menu.is_some();
            let fills = super::code_paint::selection_fills(&input.buffer, shows, &lines, window);
            #[cfg(test)]
            {
                code.fills = (fills.iter())
                    .filter_map(|b| b.iter().copied().reduce(|u, b| u.union(&b)))
                    .collect();
            }
            painted.fills = fills.into_iter().flatten().collect();
            #[cfg(test)]
            {
                code.flash_band = painted.flash_band();
            }
            if let Some(caret) = lines.caret {
                // Extra carets off the built rows are not drawn (theirs skips those far outside the view).
                painted.extra_carets = (input.buffer.extras().iter())
                    .filter(|s| lines.holds(s.head))
                    .map(|s| {
                        let at = lines.place(s.head, false);
                        let top = at.y + (line_height - caret.size.height) / 2.;
                        Bounds::new(point(at.x, top), caret.size)
                    })
                    .collect();
            }
            painted.gutter =
                super::code_gutter::layout(&code, &lines, bounds, in_view..view_end, active);
            area.lines = Some(lines);
            input.code = Some(code);
            painted
        });
        super::code_gutter::prepaint(&self.input, &mut painted.gutter, window, cx);
        painted
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        painted: &mut Painted,
        window: &mut Window,
        cx: &mut App,
    ) {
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
        super::code_paint::paint(&self.input, bounds, painted, window, cx);
        super::code_gutter::paint(&self.input, &mut painted.gutter, window, cx);
    }
}
