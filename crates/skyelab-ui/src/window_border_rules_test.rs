//! The client frame's rules GPUI's test platform can't show (`start_window_resize` does nothing there): the corners,
//! the sizes, and which edge a press resizes.

use super::window_border::{
    BORDER_SIZE, RESIZE_HIT_SIZE, SHADOW_SIZE, corner_radii, frame_insets, resize_edge, zone_rects,
};
use gpui::{Corners, Decorations, Edges, ResizeEdge, Tiling, point, px, size};

#[test]
fn corners_round_only_next_to_untiled_edges() {
    let r = px(10.0);
    let client = |tiling| Decorations::Client { tiling };
    assert_eq!(corner_radii(r, client(Tiling::default())), Corners::all(r));
    let top = Tiling {
        top: true,
        ..Tiling::default()
    };
    assert_eq!(
        corner_radii(r, client(top)),
        Corners {
            top_left: px(0.0),
            top_right: px(0.0),
            bottom_left: r,
            bottom_right: r,
        }
    );
    assert_eq!(corner_radii(r, Decorations::Server), Corners::default());
}

#[test]
fn the_sizes_are_the_old_kits() {
    let shadow = if cfg!(target_os = "linux") { 20.0 } else { 0.0 };
    assert_eq!(SHADOW_SIZE, px(shadow));
    assert_eq!(BORDER_SIZE, px(1.0));
    assert_eq!(RESIZE_HIT_SIZE, px(4.0));
}

#[test]
fn tiled_edges_drop_the_shadow_inset() {
    let s = px(20.);
    assert_eq!(frame_insets(s, &Tiling::default()), Edges::all(s));
    assert_eq!(frame_insets(s, &Tiling::tiled()), Edges::all(px(0.)));
    let left = Tiling {
        left: true,
        ..Tiling::default()
    };
    assert_eq!(
        frame_insets(s, &left),
        Edges {
            top: s,
            right: s,
            bottom: s,
            left: px(0.)
        }
    );
}

#[test]
fn the_resize_band_hugs_the_visible_frame_and_corners_win() {
    let (s, hit) = (px(20.), px(4.));
    let win = size(px(800.), px(600.));
    let free = Tiling::default();
    let edge = |x: f32, y: f32, tiling: &Tiling| {
        resize_edge(point(px(x), px(y)), win, frame_insets(s, tiling), tiling, hit)
    };
    // The frame's top-left corner is at (20, 20); the band is 4 px on each side of it.
    assert_eq!(edge(20., 20., &free), Some(ResizeEdge::TopLeft));
    assert_eq!(edge(16., 16., &free), Some(ResizeEdge::TopLeft));
    assert_eq!(edge(400., 20., &free), Some(ResizeEdge::Top));
    assert_eq!(edge(400., 580., &free), Some(ResizeEdge::Bottom));
    assert_eq!(edge(20., 300., &free), Some(ResizeEdge::Left));
    assert_eq!(edge(780., 300., &free), Some(ResizeEdge::Right));
    assert_eq!(edge(780., 580., &free), Some(ResizeEdge::BottomRight));
    // In the shadow outside the band, and inside the content: nothing.
    assert_eq!(edge(5., 300., &free), None);
    assert_eq!(edge(400., 10., &free), None);
    assert_eq!(edge(400., 300., &free), None);
    // A tiled edge gives no band; its corners fall back to the untiled edge.
    let top = Tiling {
        top: true,
        ..Tiling::default()
    };
    assert_eq!(edge(400., 0., &top), None);
    assert_eq!(edge(20., 2., &top), Some(ResizeEdge::Left));
}

#[test]
fn the_cursor_zones_cover_each_untiled_edge_then_the_corners() {
    let (s, hit) = (px(20.), px(4.));
    let win = size(px(800.), px(600.));
    let zones = zone_rects(win, s, hit, &Tiling::default());
    let edges: Vec<_> = zones.iter().map(|z| z.0).collect();
    assert_eq!(
        edges,
        [
            ResizeEdge::Top,
            ResizeEdge::Bottom,
            ResizeEdge::Left,
            ResizeEdge::Right,
            ResizeEdge::TopLeft,
            ResizeEdge::TopRight,
            ResizeEdge::BottomLeft,
            ResizeEdge::BottomRight,
        ]
    );
    // Origins are in the padded frame's coordinates: the top band starts 4 px above and left of it.
    assert_eq!(zones[0].1, point(px(-4.), px(-4.)));
    assert_eq!(zones[0].2, size(px(768.), px(8.)));
    assert_eq!(zones[3].1, point(px(756.), px(-4.)));
    assert_eq!(zones[3].2, size(px(8.), px(568.)));
    assert!(zone_rects(win, s, hit, &Tiling::tiled()).is_empty());
    let left = Tiling {
        left: true,
        ..Tiling::default()
    };
    let edges: Vec<_> = zone_rects(win, s, hit, &left).iter().map(|z| z.0).collect();
    assert_eq!(
        edges,
        [ResizeEdge::Top, ResizeEdge::Bottom, ResizeEdge::Right, ResizeEdge::TopRight, ResizeEdge::BottomRight]
    );
}
