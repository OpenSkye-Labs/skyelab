//! A text's links as accessibility nodes: one `Link` per named link (`flow::piece_links`), placed over its text,
//! whose press runs the same link hook a click does. GPUI calls `a11y_synthetic_children` only while a client is attached.

use super::text::{LinkFn, glyph_boxes, range_boxes};
use gpui::{
    A11ySubtreeBuilder, Bounds, ClickEvent, KeyboardButton, KeyboardClickEvent, Pixels,
    SharedString, TextLayout, Window, accesskit, point,
};
use std::ops::Range;

const NAME_MAX: usize = 200;

/// An accessible name from `text`, capped at [`NAME_MAX`] characters.
pub(super) fn name(text: &str) -> String {
    text.chars().take(NAME_MAX).collect()
}

pub(super) fn push(
    builder: &mut A11ySubtreeBuilder,
    layout: &TextLayout,
    links: &[(Range<usize>, SharedString, SharedString)],
    scale: f32,
) -> Vec<(accesskit::NodeId, SharedString)> {
    let glyphs = glyph_boxes(layout);
    let (origin, line_height) = (layout.bounds().origin, layout.line_height());
    let mut out = Vec::with_capacity(links.len());
    for (ix, (range, name, url)) in links.iter().enumerate() {
        let mut node = accesskit::Node::new(accesskit::Role::Link);
        node.set_label(self::name(name));
        node.add_action(accesskit::Action::Click);
        // A wrapped link is placed on its first row, so its box never covers a neighbour's.
        if let Some(&(row, left, right)) = range_boxes(&glyphs, range.clone()).first() {
            let at = Bounds::from_corners(
                point(origin.x + left, origin.y + line_height * row as f32),
                point(origin.x + right, origin.y + line_height * (row + 1) as f32),
            );
            let px = |p: Pixels| (f32::from(p) * scale) as f64;
            node.set_bounds(accesskit::Rect {
                x0: px(at.origin.x),
                y0: px(at.origin.y),
                x1: px(at.origin.x + at.size.width),
                y1: px(at.origin.y + at.size.height),
            });
        }
        let id = builder.synthetic_node_id(("link", ix));
        if builder.push_child(id, node) {
            out.push((id, url.clone()));
        }
    }
    out
}

pub(super) fn listen(
    window: &mut Window,
    nodes: &[(accesskit::NodeId, SharedString)],
    on_link: Option<&LinkFn>,
) {
    for (id, url) in nodes {
        let (url, on_link) = (url.clone(), on_link.cloned());
        window.on_a11y_action(*id, accesskit::Action::Click, move |_, window, cx| {
            let press = ClickEvent::Keyboard(KeyboardClickEvent {
                button: KeyboardButton::Enter,
                bounds: Bounds::default(),
            });
            match &on_link {
                Some(on_link) => on_link(&url, &press, window, cx),
                None => cx.open_url(&url),
            }
        });
    }
}
