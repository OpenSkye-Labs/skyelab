//! Stage 5c acceptance: our resize handle takes the room the old kit's did, at the app's 14 px rem: the band (its hit
//! area) and the hairline in it have, for each edge a dock uses, the bounds theirs had (frozen in stage 8j-1,
//! `tests/frozen/`), and its cursor is the old kit's.

use super::handle::{self, Edge};
use gpui::{
    Axis, Bounds, Context, CursorStyle, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, Render, Styled as _, TestAppContext, Window, div, px,
};

/// Which handle, in a 300x200 dock.
#[derive(Clone, Copy)]
struct Case {
    axis: Axis,
    edge: Edge,
}

impl Render for Case {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(crate::ActiveTheme::theme(&**cx).font_size);
        let Case { axis, edge } = *self;
        let band = handle::resize_handle("band", axis, edge, window, cx)
            .debug_selector(|| "band".into())
            .into_any_element();
        div()
            .size_full()
            .p(px(20.))
            .child(div().relative().w(px(300.)).h(px(200.)).child(band))
    }
}

fn draw(cx: &mut TestAppContext, case: Case) -> (Bounds<Pixels>, Bounds<Pixels>) {
    super::super::button_test::setup(cx);
    let (_, vcx) = cx.add_window_view(|_, _| case);
    vcx.run_until_parked();
    let band = vcx.debug_bounds("band").expect("the band is drawn");
    let line = vcx
        .debug_bounds("dock-handle-line")
        .expect("the hairline is drawn");
    (band, line)
}

#[gpui::test]
fn each_dock_edge_matches_the_old_kit(cx: &mut TestAppContext) {
    // Left dock: trailing edge; right dock: leading; bottom dock: its top (leading, vertical).
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for (axis, edge) in [
        (Axis::Horizontal, Edge::Trailing),
        (Axis::Horizontal, Edge::Leading),
        (Axis::Vertical, Edge::Leading),
    ] {
        let ours = draw(cx, Case { axis, edge });
        record.check(format!("{axis:?} {edge:?}"), format!("{ours:?}"));
    }
    record.finish();
}

#[test]
fn the_cursor_resizes_along_the_axis() {
    // the old kit sets `cursor_col_resize` / `cursor_row_resize` on its band.
    for (axis, want) in [
        (Axis::Horizontal, CursorStyle::ResizeColumn),
        (Axis::Vertical, CursorStyle::ResizeRow),
    ] {
        for edge in [Edge::Leading, Edge::Trailing] {
            let mut band = handle::band("c", axis, edge);
            assert_eq!(band.style().mouse_cursor, Some(want), "{axis:?} {edge:?}");
        }
    }
}
