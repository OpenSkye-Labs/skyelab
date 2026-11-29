//! A drag held still while the wheel scrolls the viewer ends where the pointer now is, as gpui-base's does.

use super::changes_model::LineKind;
use super::diff_view::Line;
use super::diff_viewer::DiffViewer;
use crate::ui::{self, ActiveTheme as _};
use gpui::{
    AppContext as _, ClipboardItem, Modifiers, MouseButton, TestAppContext, point, px, size,
};

const COPY: &str = if cfg!(target_os = "macos") {
    "cmd-c"
} else {
    "ctrl-c"
};

fn lines() -> Vec<Line> {
    (1..=2_000u32)
        .map(|i| (None, Some(i), LineKind::Added, format!("fn line_{i}(a: u8) {{}}")))
        .collect()
}

fn copied_after_wheel_hold(cx: &mut TestAppContext, ours: bool) -> String {
    cx.update(|cx| {
        gpui_component::init(cx);
        ui::install_theme(cx).expect("the bundled themes parse");
        ui::bind_keys(cx);
        super::diff_viewer::bind_keys(cx);
    });
    let v = cx.update(|cx| {
        cx.new(|cx| match ours {
            true => DiffViewer::new("/r/src/big.rs", lines(), Vec::new(), cx),
            false => DiffViewer::reference_engine("/r/src/big.rs", lines(), Vec::new(), cx),
        })
    });
    let content = v.clone();
    let (_, vcx) =
        cx.add_window_view(move |window, cx| ui::window_root(content.clone().into(), window, cx));
    vcx.simulate_resize(size(px(900.), px(600.)));
    vcx.update(|window, cx| window.set_rem_size(cx.theme().font_size));
    vcx.run_until_parked();
    let at = |vcx: &mut gpui::VisualTestContext, ix: usize, f: f32| {
        let b = vcx
            .debug_bounds(Box::leak(format!("diff-viewer-text-{ix}").into_boxed_str()))
            .expect("line is drawn");
        point(
            b.left() + b.size.width * f,
            b.top() + px(super::diff_view::ROW_H / 2.),
        )
    };
    let (a, b) = (at(vcx, 1, 0.3), at(vcx, 3, 0.5));
    vcx.simulate_event(gpui::MouseDownEvent {
        button: MouseButton::Left,
        position: a,
        modifiers: Modifiers::none(),
        click_count: 1,
        first_mouse: false,
    });
    vcx.simulate_mouse_move(b, MouseButton::Left, Modifiers::none());
    vcx.run_until_parked();
    // Two turns, a frame apart, as a wheel's notches come: gpui-base reads the rows the last frame drew.
    for _ in 0..2 {
        vcx.simulate_event(gpui::ScrollEvent {
            position: b,
            delta: gpui::ScrollDelta::Lines(point(0., -15.)),
            ..Default::default()
        });
        vcx.run_until_parked();
    }
    // Released where it was held: no move after the wheel.
    vcx.simulate_event(gpui::MouseUpEvent {
        button: MouseButton::Left,
        position: b,
        modifiers: Modifiers::none(),
        click_count: 1,
    });
    vcx.run_until_parked();
    vcx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string("nothing copied".into())));
    vcx.simulate_keystrokes(COPY);
    vcx.update(|_, cx| cx.read_from_clipboard().and_then(|c| c.text()))
        .unwrap_or_default()
}

#[gpui::test]
fn a_still_held_drag_follows_the_wheel_like_gpui_base(cx: &mut TestAppContext) {
    let theirs = copied_after_wheel_hold(cx, false);
    let ours = copied_after_wheel_hold(cx, true);
    super::markdown_draw_test::freeze("lines copied", &theirs.lines().count());
    assert_eq!(
        ours.lines().count(),
        theirs.lines().count(),
        "wheel under a held drag: ours copied {ours:?}, gpui-base {theirs:?}"
    );
}
