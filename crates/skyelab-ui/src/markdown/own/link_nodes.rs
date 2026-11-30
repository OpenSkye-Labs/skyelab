//! A text's links as accessibility nodes (#36): one `Link` per link, named by its text and placed over it, whose
//! press runs the same link hook a click does. GPUI builds them only while an accessibility client is attached.

use super::text::{LinkFn, glyph_boxes, range_boxes};
use gpui::{
    A11ySubtreeBuilder, Bounds, ClickEvent, KeyboardButton, KeyboardClickEvent, Pixels,
    SharedString, TextLayout, Window, accesskit, point,
};
use std::ops::Range;

/// A name is the link's visible text, cut to this many characters (agent text can be long).
const NAME_MAX: usize = 200;

/// Pushes a node per link of `text` under the text's node; returns each node's id with the link's target.
pub(super) fn push(
    builder: &mut A11ySubtreeBuilder,
    layout: &TextLayout,
    text: &str,
    links: &[(Range<usize>, SharedString)],
    scale: f32,
) -> Vec<(accesskit::NodeId, SharedString)> {
    let glyphs = glyph_boxes(layout);
    let (origin, line_height) = (layout.bounds().origin, layout.line_height());
    let mut out = Vec::with_capacity(links.len());
    for (ix, (range, url)) in links.iter().enumerate() {
        let Some(shown) = text.get(range.clone()) else {
            continue;
        };
        let mut node = accesskit::Node::new(accesskit::Role::Link);
        node.set_label(shown.chars().take(NAME_MAX).collect::<String>());
        node.add_action(accesskit::Action::Click);
        let boxes = range_boxes(&glyphs, range.clone());
        if let (Some(first), Some(last)) = (boxes.first(), boxes.last()) {
            let left = boxes.iter().map(|b| b.1).fold(first.1, Pixels::min);
            let right = boxes.iter().map(|b| b.2).fold(first.2, Pixels::max);
            let at = Bounds::from_corners(
                point(origin.x + left, origin.y + line_height * first.0 as f32),
                point(
                    origin.x + right,
                    origin.y + line_height * (last.0 + 1) as f32,
                ),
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

/// Opens each pushed link on an accessibility press, as a click on it would.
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
