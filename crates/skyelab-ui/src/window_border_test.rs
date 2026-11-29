//! Own UI kit, stage 8j (.agent/plans/2026-11-30-own-ui-kit-window-root.md), criterion 10: when GPUI gives a window
//! client decorations (Linux Wayland without server decorations), the root draws the frame gpui-component 0.11's
//! `window_border` drew: a shadow inset (20 px on Linux, none elsewhere), a 1 px border on each untiled edge, and
//! nothing on tiled edges. The numbers were taken from theirs: this file passes on the base commit, before the swap.

use crate as ui;
use gpui::{
    AppContext as _, Bounds, Context, Decorations, IntoElement, ParentElement as _, Pixels, Render,
    Styled as _, TestAppContext, Tiling, VisualTestContext, Window, canvas, div, point, px, size,
};
use std::{cell::Cell, rc::Rc};

const SHADOW: f32 = if cfg!(target_os = "linux") { 20. } else { 0. };
const BORDER: f32 = 1.;

struct Probe(Rc<Cell<Option<Bounds<Pixels>>>>);

impl Render for Probe {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let seen = self.0.clone();
        div()
            .size_full()
            .child(canvas(move |bounds, _, _| seen.set(Some(bounds)), |_, _, _, _| {}).size_full())
    }
}

fn window(cx: &mut TestAppContext) -> (Rc<Cell<Option<Bounds<Pixels>>>>, &mut VisualTestContext) {
    ui::test_support::setup(cx);
    let seen = Rc::new(Cell::new(None));
    let (_, vcx) = cx.add_window_view({
        let seen = seen.clone();
        move |window, cx| {
            let probe = cx.new(|_| Probe(seen.clone()));
            ui::window_root(probe.into(), window, cx)
        }
    });
    vcx.simulate_resize(size(px(800.), px(600.)));
    vcx.run_until_parked();
    (seen, vcx)
}

fn content(
    seen: &Rc<Cell<Option<Bounds<Pixels>>>>,
    vcx: &mut VisualTestContext,
    decorations: Decorations,
) -> Bounds<Pixels> {
    let handle = vcx.update(|window, _| window.window_handle());
    vcx.cx
        .simulate_window_decorations_change(handle, decorations);
    vcx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    vcx.run_until_parked();
    seen.get().expect("the content drew")
}

fn inset(top: f32, right: f32, bottom: f32, left: f32) -> Bounds<Pixels> {
    Bounds {
        origin: point(px(left), px(top)),
        size: size(px(800. - left - right), px(600. - top - bottom)),
    }
}

#[gpui::test]
fn server_decorations_leave_the_content_the_whole_window(cx: &mut TestAppContext) {
    let (seen, vcx) = window(cx);
    assert_eq!(
        content(&seen, vcx, Decorations::Server),
        inset(0., 0., 0., 0.)
    );
}

#[gpui::test]
fn an_untiled_client_window_gets_the_shadow_inset_and_a_border(cx: &mut TestAppContext) {
    let (seen, vcx) = window(cx);
    let edge = SHADOW + BORDER;
    assert_eq!(
        content(
            &seen,
            vcx,
            Decorations::Client {
                tiling: Tiling::default()
            }
        ),
        inset(edge, edge, edge, edge)
    );
}

#[gpui::test]
fn tiled_edges_get_neither_shadow_nor_border(cx: &mut TestAppContext) {
    let (seen, vcx) = window(cx);
    let edge = SHADOW + BORDER;
    let left_half = Tiling {
        top: true,
        left: true,
        bottom: true,
        right: false,
    };
    assert_eq!(
        content(&seen, vcx, Decorations::Client { tiling: left_half }),
        inset(0., edge, 0., 0.)
    );
    // Tiled on every side (maximized): the shadow goes and so does the border.
    assert_eq!(
        content(
            &seen,
            vcx,
            Decorations::Client {
                tiling: Tiling::tiled()
            }
        ),
        inset(0., 0., 0., 0.)
    );
    // Back to server decorations: the frame goes away again.
    assert_eq!(
        content(&seen, vcx, Decorations::Server),
        inset(0., 0., 0., 0.)
    );
}

/// The root really hands the platform its inset (the compositor needs it to treat the shadow as outside the window),
/// and keeps the full shadow when tiled everywhere: clearing it made the first resize after a restore jump larger.
#[gpui::test]
fn the_platform_gets_the_full_shadow_inset_even_when_tiled(cx: &mut TestAppContext) {
    let (seen, vcx) = window(cx);
    let inset = |vcx: &mut VisualTestContext| vcx.update(|window, _| window.client_inset());
    content(&seen, vcx, Decorations::Server);
    assert_eq!(inset(vcx), None, "server decorations set no inset");
    for tiling in [Tiling::default(), Tiling::tiled()] {
        content(&seen, vcx, Decorations::Client { tiling });
        assert_eq!(inset(vcx), Some(px(SHADOW)), "{tiling:?}");
    }
}
