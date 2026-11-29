//! A code editor's fold chevrons, as gpui-base's code editor drew them (`base/element.rs` `layout_fold_icons`,
//! `paint_fold_icons`): a 14 px chevron 2 px into the 18 px lane right of the line numbers, on each row in view where a fold
//! starts; a down chevron, a right one when folded; drawn while the pointer is in the gutter, on the caret's line and
//! on folded lines; a press folds or unfolds and never reaches the text. Each is a button for assistive clients too,
//! drawn or not ("Fold line 4"), which theirs was not.

use super::TextInput;
use super::code_editor::Code;
use super::code_element::{FOLD_LANE, NUMBER_GAP};
use super::text_area::Lines;
use gpui::{
    AnyElement, App, Bounds, CursorStyle, Entity, Hitbox, HitboxBehavior, Hsla,
    InteractiveElement as _, IntoElement as _, MouseButton, MouseMoveEvent, Pixels, Role,
    StatefulInteractiveElement as _, Styled as _, TransformationMatrix, Window, div, point, px,
    size,
};
use gpui_base::TestSupportExt as _;
use std::ops::Range;

const ICON: Pixels = px(14.);
const RIGHT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m9 18 6-6-6-6"/></svg>"#;
const DOWN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m6 9 6 6 6-6"/></svg>"#;

pub(super) struct Chevron {
    line: usize,
    folded: bool,
    bounds: Bounds<Pixels>,
    element: Option<AnyElement>,
}

#[derive(Default)]
pub(super) struct Gutter {
    area: Bounds<Pixels>,
    hitbox: Option<Hitbox>,
    chevrons: Vec<Chevron>,
    active: usize,
    color: Hsla,
}

/// The gutter of a frame: the box left of the text, and a chevron on each row in `view` where a fold starts.
pub(super) fn layout(
    code: &Code,
    lines: &Lines,
    bounds: Bounds<Pixels>,
    view: Range<usize>,
    active: usize,
    color: Hsla,
) -> Gutter {
    let lh = lines.line_height;
    let map = &code.map;
    let candidates = &code.syntax.candidates;
    let chevrons = view
        .filter_map(|r| {
            let (line, k) = map.line_of_row(r);
            let start = map.line_start(line);
            if k > 0
                || candidates
                    .binary_search_by_key(&start, |f| f.start)
                    .is_err()
            {
                return None;
            }
            let top = lines.top(r);
            let origin = point(
                lines.bounds.left() - NUMBER_GAP - FOLD_LANE + (FOLD_LANE - ICON) / 2.,
                top + (lh - ICON) / 2.,
            );
            Some(Chevron {
                line,
                folded: code.folds.is_folded(start),
                bounds: Bounds::new(origin, size(ICON, ICON)),
                element: None,
            })
        })
        .collect();
    Gutter {
        area: Bounds::from_corners(bounds.origin, point(lines.bounds.left(), bounds.bottom())),
        hitbox: None,
        chevrons,
        active,
        color,
    }
}

/// Lays out each chevron's button and the gutter's hit box.
pub(super) fn prepaint(
    input: &Entity<TextInput>,
    gutter: &mut Gutter,
    window: &mut Window,
    cx: &mut App,
) {
    gutter.hitbox = Some(window.insert_hitbox(gutter.area, HitboxBehavior::Normal));
    for c in &mut gutter.chevrons {
        let line = c.line;
        let toggle = {
            let input = input.clone();
            move |cx: &mut App| input.update(cx, |i, cx| i.toggle_fold(line, cx))
        };
        let press = toggle.clone();
        let verb = if c.folded { "Unfold" } else { "Fold" };
        let mut el = div()
            .id(("fold-chevron", line))
            .size(ICON)
            .role(Role::Button)
            .aria_label(format!("{verb} line {}", line + 1))
            .aria_expanded(!c.folded)
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                cx.stop_propagation();
                press(cx);
            })
            .on_a11y_action(gpui::accesskit::Action::Click, move |_, _, cx| toggle(cx))
            .test_support()
            .into_any_element();
        el.prepaint_as_root(c.bounds.origin, c.bounds.size.into(), window, cx);
        c.element = Some(el);
    }
}

pub(super) fn paint(
    input: &Entity<TextInput>,
    gutter: &mut Gutter,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(hitbox) = gutter.hitbox.clone() else {
        return;
    };
    window.set_cursor_style(CursorStyle::Arrow, &hitbox);
    let hovered = hitbox.is_hovered(window);
    if !gutter.chevrons.is_empty() {
        // Moving the pointer repaints nothing by itself: repaint when it enters or leaves the gutter.
        let id = input.entity_id();
        window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| {
            if phase.bubble() && hitbox.is_hovered(window) != hovered {
                cx.notify(id);
            }
        });
    }
    for c in &mut gutter.chevrons {
        if let Some(el) = c.element.as_mut() {
            el.paint(window, cx);
        }
        if !hovered && c.line != gutter.active && !c.folded {
            continue;
        }
        let (path, svg) = match c.folded {
            true => ("input-fold-chevron-right", RIGHT),
            false => ("input-fold-chevron-down", DOWN),
        };
        if let Err(e) = window.paint_svg(
            c.bounds,
            path.into(),
            Some(svg),
            TransformationMatrix::default(),
            gutter.color,
            cx,
        ) {
            use skyelab_core::debug;
            debug::record(|| {
                debug::Entry::new(debug::Kind::Frame, "fold chevron not drawn")
                    .detail(e.to_string())
            });
        }
    }
}
