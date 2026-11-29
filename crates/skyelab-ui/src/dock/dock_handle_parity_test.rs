//! Stage 5c acceptance: our resize handle takes the room gpui-base's did, at the app's 14 px rem: the band (its hit
//! area) and the hairline in it have the same bounds for each edge a dock uses, and its cursor is gpui-base's.
//! gpui-base's handle is the reference here (`kit_boundaries_test` allows this file), until stage 8 drops the crate.

use super::handle::{self, Edge, HandleState};
use gpui::{
    Axis, Bounds, Context, CursorStyle, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, Render, Styled as _, TestAppContext, Window, div, px,
};
use std::rc::Rc;

/// Which handle, in a 300x200 dock.
#[derive(Clone, Copy)]
struct Case {
    axis: Axis,
    edge: Edge,
    base: bool,
}

impl Render for Case {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(crate::ActiveTheme::theme(&**cx).font_size);
        let Case { axis, edge, base } = *self;
        let band = if base {
            let edge = match edge {
                Edge::Leading => gpui_base::HandleEdge::Leading,
                Edge::Trailing => gpui_base::HandleEdge::Trailing,
            };
            gpui_base::resize_handle::<(), gpui::Empty>("band", axis)
                .inside(edge)
                .with_appearance(Rc::new(move |_, window, cx| {
                    Some(handle::render(
                        "band".into(),
                        axis,
                        HandleState::Idle,
                        window,
                        cx,
                    ))
                }))
                .debug_selector(|| "band".into())
                .into_any_element()
        } else {
            handle::resize_handle("band", axis, edge, window, cx)
                .debug_selector(|| "band".into())
                .into_any_element()
        };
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
fn each_dock_edge_matches_gpui_base(cx: &mut TestAppContext) {
    // Left dock: trailing edge; right dock: leading; bottom dock: its top (leading, vertical).
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for (axis, edge) in [
        (Axis::Horizontal, Edge::Trailing),
        (Axis::Horizontal, Edge::Leading),
        (Axis::Vertical, Edge::Leading),
    ] {
        let theirs = draw(
            cx,
            Case {
                axis,
                edge,
                base: true,
            },
        );
        let ours = draw(
            cx,
            Case {
                axis,
                edge,
                base: false,
            },
        );
        assert_eq!(ours, theirs, "{axis:?} {edge:?}: band and hairline bounds");
        record.check(format!("{axis:?} {edge:?}"), format!("{theirs:?}"));
    }
    record.finish();
}

#[test]
fn the_cursor_is_gpui_base_s() {
    // gpui-base sets `cursor_col_resize` / `cursor_row_resize` on its band.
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
