//! A text area's inline tokens as elements: each is drawn by the field's renderer inside the old kit's token box (one
//! line high, never wider than the row, the arrow cursor), measured before the rows wrap and placed after.

use super::text_input::TextInput;
use super::text_tokens::{TokenContext, TokenRenderer, TokenSpan};
use gpui::{
    AnyElement, App, AvailableSpace, Entity, IntoElement, ParentElement as _, Pixels, Styled as _,
    Window, div, point, px, size,
};
use std::{ops::Range, rc::Rc};

/// Each token's bytes and natural width, in order.
pub(super) type Chips = Rc<Vec<(Range<usize>, Pixels)>>;

/// What drawing a token needs from its input, taken so the renderer can be called with the app.
struct Draw {
    render: Option<TokenRenderer>,
    selection: Range<usize>,
}

impl Draw {
    fn of(input: &Entity<TextInput>, cx: &App) -> Self {
        let i = input.read(cx);
        Self {
            render: i.frame.token_renderer.clone(),
            selection: i.buffer.range(),
        }
    }
}

fn element(
    span: &TokenSpan,
    line_height: Pixels,
    width: Pixels,
    draw: &Draw,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let r = span.range();
    let ctx = TokenContext {
        span: span.clone(),
        selected: draw.selection.start < r.end && r.start < draw.selection.end,
        line_height,
        available_width: width,
    };
    let inner = match draw.render.clone() {
        Some(render) => render(&ctx, window, cx),
        None => div().child(span.token().label().clone()).into_any_element(),
    };
    div()
        .flex()
        .items_center()
        .h(line_height)
        .max_w(width)
        .overflow_hidden()
        // A token is an object, not text.
        .cursor_default()
        .child(inner)
        .into_any_element()
}

fn layout(
    el: &mut AnyElement,
    line_height: Pixels,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Size<Pixels> {
    el.layout_as_root(
        size(
            AvailableSpace::MaxContent,
            AvailableSpace::Definite(line_height),
        ),
        window,
        cx,
    )
}

/// Each token's width before the rows are known; nothing to draw for a field without tokens.
pub(super) fn measure_chips(
    input: &Entity<TextInput>,
    line_height: Pixels,
    window: &mut Window,
    cx: &mut App,
) -> Chips {
    let spans = input.read(cx).tokens().to_vec();
    if spans.is_empty() {
        return Chips::default();
    }
    let draw = Draw::of(input, cx);
    let mut out = Vec::with_capacity(spans.len());
    for span in &spans {
        let mut el = element(span, line_height, px(f32::MAX / 2.), &draw, window, cx);
        out.push((
            span.range(),
            layout(&mut el, line_height, window, cx).width.max(px(1.)),
        ));
    }
    Rc::new(out)
}

/// The tokens' elements at their places in the rows the input's last prepaint laid out, the rows in view only.
pub(super) fn place_chips(
    input: &Entity<TextInput>,
    row_width: Pixels,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    let mut places = Vec::new();
    {
        let i = input.read(cx);
        let Some(lines) = i.area.as_ref().and_then(|a| a.lines.as_ref()) else {
            return Vec::new();
        };
        let first = (lines.scroll_y / lines.line_height).floor().max(0.) as usize;
        for (r, row) in lines
            .rows
            .iter()
            .enumerate()
            .skip(first)
            .take(lines.page() + 2)
        {
            let top = lines.bounds.top() - lines.scroll_y + lines.line_height * r as f32;
            for p in row.pieces.iter().filter(|p| p.line.is_none() && !p.tab) {
                if let Some(span) = i.tokens().iter().find(|s| s.range() == p.range) {
                    places.push((
                        span.clone(),
                        point(lines.bounds.left() + row.x + p.x, top),
                        lines.line_height,
                    ));
                }
            }
        }
    }
    let draw = Draw::of(input, cx);
    places
        .into_iter()
        .map(|(span, origin, line_height)| {
            let mut el = element(&span, line_height, row_width, &draw, window, cx);
            layout(&mut el, line_height, window, cx);
            el.prepaint_at(origin, window, cx);
            el
        })
        .collect()
}
