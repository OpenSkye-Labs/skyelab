//! The client-side window frame: shadow, 1 px border, resize bands and cursors, drawn only when GPUI gives the window
//! client decorations (Linux Wayland without server decorations, e.g. GNOME). Ported from the old kit 0.11, itself from
//! Zed's `window_shadow` example. With server decorations it is a plain full-size div.

use super::ActiveTheme as _;
use gpui::{
    AnyElement, App, BoxShadow, Corners, CursorStyle, Decorations, Edges, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Pixels, Point,
    ResizeEdge, Size, Styled as _, Tiling, Window, div, point, prelude::FluentBuilder as _, px,
};

#[cfg(not(target_os = "linux"))]
pub(crate) const SHADOW_SIZE: Pixels = px(0.0);
#[cfg(target_os = "linux")]
pub(crate) const SHADOW_SIZE: Pixels = px(20.0);
pub(crate) const BORDER_SIZE: Pixels = px(1.0);
/// Half-width of the resize band on each side of the visible frame.
pub(crate) const RESIZE_HIT_SIZE: Pixels = px(4.0);
/// No theme rounds the window, so the corners stay square.
const WINDOW_RADIUS: Pixels = px(0.0);

/// `content` inside the frame. Both shapes keep the `window-backdrop` id, so a change of decorations at runtime keeps
/// every element id path (and the keyed state under it).
pub fn window_border(content: AnyElement, window: &mut Window, cx: &App) -> AnyElement {
    let Decorations::Client { tiling } = window.window_decorations() else {
        return div()
            .id("window-backdrop")
            .size_full()
            .child(content)
            .into_any_element();
    };
    // The platform inset stays the full shadow even when tiled everywhere: clearing it makes the first resize after a
    // restore count the shadow twice, and the window jumps larger.
    let platform_inset = SHADOW_SIZE;
    let visual_shadow = if all_tiled(&tiling) {
        px(0.0)
    } else {
        SHADOW_SIZE
    };
    window.set_client_inset(platform_inset);
    let radii = corner_radii(WINDOW_RADIUS, Decorations::Client { tiling });
    window.set_client_corner_radii(radii);
    let window_size = window.window_bounds().get_bounds().size;
    let opacity = if window.is_window_active() { 1.0 } else { 0.7 };
    let shadow = |blur: f32, spread: f32, y: f32| BoxShadow {
        color: Hsla {
            h: 0.,
            s: 0.,
            l: 0.,
            a: 0.18 * opacity,
        },
        blur_radius: px(blur),
        spread_radius: px(spread),
        offset: point(px(0.0), px(y)),
        inset: false,
    };

    div()
        .id("window-backdrop")
        .bg(gpui::transparent_black())
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded_tl(radii.top_left)
        .rounded_tr(radii.top_right)
        .rounded_bl(radii.bottom_left)
        .rounded_br(radii.bottom_right)
        .when(!tiling.top, |d| d.pt(visual_shadow))
        .when(!tiling.bottom, |d| d.pb(visual_shadow))
        .when(!tiling.left, |d| d.pl(visual_shadow))
        .when(!tiling.right, |d| d.pr(visual_shadow))
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            let Decorations::Client { tiling } = window.window_decorations() else {
                return;
            };
            if !window.is_resizable() || all_tiled(&tiling) {
                return;
            }
            let size = window.window_bounds().get_bounds().size;
            let insets = frame_insets(platform_inset, &tiling);
            if let Some(edge) = resize_edge(
                window.mouse_position(),
                size,
                insets,
                &tiling,
                RESIZE_HIT_SIZE,
            ) {
                super::selection::suppress(window, cx);
                cx.stop_active_drag(window);
                cx.stop_propagation();
                window.start_window_resize(edge);
            }
        })
        .size_full()
        .child(
            div()
                .cursor(CursorStyle::default())
                .flex_1()
                .min_h_0()
                .min_w_0()
                .overflow_hidden()
                .rounded_tl(radii.top_left)
                .rounded_tr(radii.top_right)
                .rounded_bl(radii.bottom_left)
                .rounded_br(radii.bottom_right)
                .border_color(cx.theme().border)
                .when(!tiling.top, |d| d.border_t(BORDER_SIZE))
                .when(!tiling.bottom, |d| d.border_b(BORDER_SIZE))
                .when(!tiling.left, |d| d.border_l(BORDER_SIZE))
                .when(!tiling.right, |d| d.border_r(BORDER_SIZE))
                // Kept within SHADOW_SIZE: GPUI doesn't grow paint bounds for blur, so more would be cut off.
                .when(!tiling.is_tiled(), |d| {
                    d.shadow(vec![shadow(10., -1., 2.), shadow(3., 0., 1.)])
                })
                .on_mouse_move(|_, _, cx| cx.stop_propagation())
                .bg(gpui::transparent_black())
                .child(content),
        )
        .when(window.is_resizable(), |d| {
            d.child(div().absolute().size_full().children(resize_hit_zones(
                window_size,
                platform_inset,
                RESIZE_HIT_SIZE,
                &tiling,
            )))
        })
        .into_any_element()
}

fn all_tiled(tiling: &Tiling) -> bool {
    tiling.top && tiling.bottom && tiling.left && tiling.right
}

/// Each corner rounds only next to two untiled edges, and only with client decorations.
pub(crate) fn corner_radii(radius: Pixels, decorations: Decorations) -> Corners<Pixels> {
    let Decorations::Client { tiling } = decorations else {
        return Corners::default();
    };
    let corner = |rounded: bool| if rounded { radius } else { px(0.0) };
    Corners {
        top_left: corner(!tiling.top && !tiling.left),
        top_right: corner(!tiling.top && !tiling.right),
        bottom_left: corner(!tiling.bottom && !tiling.left),
        bottom_right: corner(!tiling.bottom && !tiling.right),
    }
}

/// Per-side inset of the visible frame from the window bounds: the shadow, except on tiled edges.
pub(crate) fn frame_insets(shadow: Pixels, tiling: &Tiling) -> Edges<Pixels> {
    let side = |tiled: bool| if tiled { px(0.0) } else { shadow };
    Edges {
        top: side(tiling.top),
        right: side(tiling.right),
        bottom: side(tiling.bottom),
        left: side(tiling.left),
    }
}

fn cursor_for(edge: ResizeEdge) -> CursorStyle {
    match edge {
        ResizeEdge::Top | ResizeEdge::Bottom => CursorStyle::ResizeUpDown,
        ResizeEdge::Left | ResizeEdge::Right => CursorStyle::ResizeLeftRight,
        ResizeEdge::TopLeft | ResizeEdge::BottomRight => CursorStyle::ResizeUpLeftDownRight,
        ResizeEdge::TopRight | ResizeEdge::BottomLeft => CursorStyle::ResizeUpRightDownLeft,
    }
}

/// Cursor-only zones over each untiled edge and corner (corners last, so they win the hit test); the press itself is
/// handled by the backdrop through [`resize_edge`].
fn resize_hit_zones(
    window_size: Size<Pixels>,
    shadow: Pixels,
    hit: Pixels,
    tiling: &Tiling,
) -> Vec<AnyElement> {
    zone_rects(window_size, shadow, hit, tiling)
        .into_iter()
        .map(|(edge, origin, size)| {
            div()
                .absolute()
                .left(origin.x)
                .top(origin.y)
                .w(size.width)
                .h(size.height)
                .cursor(cursor_for(edge))
                .into_any_element()
        })
        .collect()
}

/// Each zone's edge, origin (in the padded frame's coordinates) and size, in drawing order.
pub(crate) fn zone_rects(
    window_size: Size<Pixels>,
    shadow: Pixels,
    hit: Pixels,
    tiling: &Tiling,
) -> Vec<(ResizeEdge, Point<Pixels>, Size<Pixels>)> {
    if all_tiled(tiling) {
        return Vec::new();
    }
    let insets = frame_insets(shadow, tiling);
    let (left, top) = (insets.left, insets.top);
    let right = window_size.width - insets.right;
    let bottom = window_size.height - insets.bottom;
    let frame_origin = point(insets.left, insets.top);
    let band = hit + hit;
    let span_x = right - left + band;
    let span_y = bottom - top + band;
    let candidates = [
        (
            !tiling.top,
            ResizeEdge::Top,
            point(left, top),
            Size::new(span_x, band),
        ),
        (
            !tiling.bottom,
            ResizeEdge::Bottom,
            point(left, bottom),
            Size::new(span_x, band),
        ),
        (
            !tiling.left,
            ResizeEdge::Left,
            point(left, top),
            Size::new(band, span_y),
        ),
        (
            !tiling.right,
            ResizeEdge::Right,
            point(right, top),
            Size::new(band, span_y),
        ),
        (
            !tiling.top && !tiling.left,
            ResizeEdge::TopLeft,
            point(left, top),
            Size::new(band, band),
        ),
        (
            !tiling.top && !tiling.right,
            ResizeEdge::TopRight,
            point(right, top),
            Size::new(band, band),
        ),
        (
            !tiling.bottom && !tiling.left,
            ResizeEdge::BottomLeft,
            point(left, bottom),
            Size::new(band, band),
        ),
        (
            !tiling.bottom && !tiling.right,
            ResizeEdge::BottomRight,
            point(right, bottom),
            Size::new(band, band),
        ),
    ];
    candidates
        .into_iter()
        .filter(|(shown, ..)| *shown)
        .map(|(_, edge, at, size)| (edge, at - point(hit, hit) - frame_origin, size))
        .collect()
}

/// The edge a press at `pos` resizes: a band `hit` wide on each side of the visible frame (not the shadow), corners
/// before edges, nothing on a tiled edge.
pub(crate) fn resize_edge(
    pos: Point<Pixels>,
    size: Size<Pixels>,
    insets: Edges<Pixels>,
    tiling: &Tiling,
    hit: Pixels,
) -> Option<ResizeEdge> {
    let (left, top) = (insets.left, insets.top);
    let right = size.width - insets.right;
    let bottom = size.height - insets.bottom;
    let near = |v: Pixels, at: Pixels| v >= at - hit && v <= at + hit;
    let between = |v: Pixels, lo: Pixels, hi: Pixels| v >= lo - hit && v <= hi + hit;
    let on_left = near(pos.x, left) && between(pos.y, top, bottom);
    let on_right = near(pos.x, right) && between(pos.y, top, bottom);
    let on_top = near(pos.y, top) && between(pos.x, left, right);
    let on_bottom = near(pos.y, bottom) && between(pos.x, left, right);
    [
        (
            !tiling.top && !tiling.left && on_top && on_left,
            ResizeEdge::TopLeft,
        ),
        (
            !tiling.top && !tiling.right && on_top && on_right,
            ResizeEdge::TopRight,
        ),
        (
            !tiling.bottom && !tiling.left && on_bottom && on_left,
            ResizeEdge::BottomLeft,
        ),
        (
            !tiling.bottom && !tiling.right && on_bottom && on_right,
            ResizeEdge::BottomRight,
        ),
        (!tiling.top && on_top, ResizeEdge::Top),
        (!tiling.bottom && on_bottom, ResizeEdge::Bottom),
        (!tiling.left && on_left, ResizeEdge::Left),
        (!tiling.right && on_right, ResizeEdge::Right),
    ]
    .into_iter()
    .find_map(|(hit, edge)| hit.then_some(edge))
}
