//! Draws a multi-line text input: each paragraph wrapped into rows (`text_wrap`), the selection row by row, the
//! composition underline and the caret, scrolled so the caret shows. Its height follows the rows between the
//! field's minimum and maximum. It never notifies from layout or paint.

use super::ActiveTheme as _;
use super::text_area::{Lines, RIGHT_MARGIN, Row};
use super::text_input::{DISABLED_TEXT, TextInput};
use super::text_wrap::wrap;
use gpui::{
    App, AvailableSpace, Bounds, DispatchPhase, Element, ElementId, ElementInputHandler, Entity,
    Font, GlobalElementId, Hsla, InspectorElementId, LayoutId, MouseButton, MouseMoveEvent,
    MouseUpEvent, PathBuilder, Pixels, SharedString, Style, TextAlign, TextRun, UnderlineStyle,
    Window, fill, point, px, relative, size,
};
use std::ops::Range;

const CARET_WIDTH: Pixels = px(1.);

/// The rows of `text` at `width`: each paragraph's wrapped ranges (bytes of `text`) and continuation indent.
fn rows_of(
    text: &str,
    width: Pixels,
    font: &Font,
    font_size: Pixels,
    window: &mut Window,
) -> Vec<(Range<usize>, Pixels)> {
    let mut out = Vec::new();
    let mut start = 0;
    for para in text.split('\n') {
        let measure = |r: Range<usize>, window: &mut Window| {
            let run = TextRun {
                len: r.len(),
                font: font.clone(),
                color: Hsla::default(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let s: SharedString = para[r].to_owned().into();
            window
                .text_system()
                .shape_line(s, font_size, &[run], None)
                .width()
        };
        let wrapped = wrap(para, width, |r| measure(r, window));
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
    type RequestLayoutState = ();
    type PrepaintState = ();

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
        _: &mut App,
    ) -> (LayoutId, ()) {
        let style = window.text_style();
        let (font, font_size) = (style.font(), style.font_size.to_pixels(window.rem_size()));
        let line_height = window.line_height();
        let scale = window.scale_factor();
        let input = self.input.clone();
        let mut layout = Style::default();
        layout.size.width = relative(1.).into();
        let id = window.request_measured_layout(layout, move |known, available, window, cx| {
            let width = known.width.unwrap_or(match available.width {
                AvailableSpace::Definite(w) => w,
                _ => px(0.),
            });
            let (text, area_rows) = {
                let i = input.read(cx);
                let a = i
                    .area
                    .as_ref()
                    .expect("a text area element draws a multi-line input");
                (i.buffer.text().to_owned(), (a.min_rows, a.max_rows))
            };
            let rows = rows_of(&text, width - RIGHT_MARGIN, &font, font_size, window).len();
            let rows = rows.clamp(area_rows.0, area_rows.1);
            // Whole device pixels, or the box snaps shorter than its rows at fractional scales.
            let height = ((line_height * rows as f32 * scale).ceil()) / scale;
            size(width, height)
        });
        (id, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let muted = cx.theme().muted_foreground;
        let style = window.text_style();
        let (font, font_size) = (style.font(), style.font_size.to_pixels(window.rem_size()));
        let line_height = window.line_height();
        self.input.update(cx, |input, _| {
            let shows_caret = input.focus.is_focused(window) && !input.is_disabled();
            let text = input.buffer.text().to_owned();
            let empty = text.is_empty();
            let color = if empty { muted } else { style.color };
            let color = if input.is_disabled() {
                color.opacity(DISABLED_TEXT)
            } else {
                color
            };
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
                rows_of(
                    &shown,
                    bounds.size.width - RIGHT_MARGIN,
                    &font,
                    font_size,
                    window,
                )
            };
            let marked = input.buffer.marked().unwrap_or(0..0);
            let rows = ranges
                .into_iter()
                .map(|(range, x)| {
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
                    let s: SharedString = shown[range.clone()].to_owned().into();
                    let line = window.text_system().shape_line(s, font_size, &runs, None);
                    let range = if empty { 0..0 } else { range };
                    Row { range, x, line }
                })
                .collect();
            let area = input
                .area
                .as_mut()
                .expect("a text area element draws a multi-line input");
            let mut lines = Lines {
                text,
                rows,
                bounds,
                line_height,
                scroll_y: px(0.),
                caret: None,
            };
            // The scrollbar covers the padded box, as gpui-base's did: the padding above, below and to the right.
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
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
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
        self.on_drag(window);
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
            .map(|(r, row)| {
                let top = bounds.top() - lines.scroll_y + line_height * r as f32;
                (point(bounds.left() + row.x, top), row.line.clone())
            })
            .collect();
        let caret = lines.caret.filter(|_| active && input.blink.visible);
        for (origin, line) in shown {
            _ = line.paint(origin, line_height, TextAlign::Left, None, window, cx);
        }
        if let Some(mut caret) = caret {
            let scale = window.scale_factor();
            caret.origin.x = (caret.origin.x * scale).round() / scale;
            window.paint_quad(fill(caret, caret_color));
        }
    }
}

impl TextAreaElement {
    /// A drag keeps selecting outside the field, so it listens to the window.
    fn on_drag(&self, window: &mut Window) {
        let input = self.input.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble || !input.read(cx).selecting {
                return;
            }
            input.update(cx, |input, cx| {
                if event.pressed_button == Some(MouseButton::Left) {
                    input.drag_to(event.position, window, cx);
                } else {
                    input.selecting = false;
                }
            });
        });
        let input = self.input.clone();
        window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
            if phase == DispatchPhase::Capture && input.read(cx).selecting {
                input.update(cx, |input, _| input.selecting = false);
            }
        });
    }
}
