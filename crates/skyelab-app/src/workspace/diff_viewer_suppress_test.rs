//! Own UI kit, stage 8g-2, criterion 3: a drag that starts on a `ui::Button` drawn over the diff viewer, or in a
//! `ui::TextInput` beside it, selects no diff text, though it moves across the rows.

use super::changes_model::LineKind;
use super::diff_viewer::DiffViewer;
use crate::ui::{self, Button, TextField, TextInput};
use gpui::{
    AppContext as _, ClipboardItem, Context, Entity, IntoElement, Modifiers, MouseButton, Render,
    TestAppContext, VisualTestContext, Window, div, point, prelude::*, px, size,
};

struct Page {
    viewer: Entity<DiffViewer>,
    field: Option<Entity<TextInput>>,
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let field = self
            .field
            .get_or_insert_with(|| cx.new(|cx| TextInput::new(window, cx).placeholder("Type")))
            .clone();
        div()
            .size_full()
            .child(
                div()
                    .debug_selector(|| "field".into())
                    .w(px(140.))
                    .child(TextField::new(&field)),
            )
            .child(
                div()
                    .relative()
                    .w(px(600.))
                    .h(px(400.))
                    .child(self.viewer.clone())
                    .child(
                        div()
                            .absolute()
                            .top(px(30.))
                            .left(px(120.))
                            .debug_selector(|| "button".into())
                            .child(Button::new("over").label("Over").on_click(|_, _, _| {})),
                    ),
            )
    }
}

fn copied_after_drag(vcx: &mut VisualTestContext, from: &'static str) -> String {
    let start = vcx.debug_bounds(from).expect("control: the control is drawn").center();
    let fourth = vcx
        .debug_bounds("diff-viewer-text-3")
        .expect("control: line 4 is drawn");
    let to = point(fourth.right() - px(2.), fourth.center().y);
    vcx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string("nothing copied".into())));
    vcx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    vcx.run_until_parked();
    vcx.update(ui::selection::copy);
    vcx.update(|_, cx| cx.read_from_clipboard().and_then(|c| c.text()))
        .unwrap_or_default()
}

#[gpui::test]
fn a_press_on_a_control_starts_no_diff_selection(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        ui::install_theme(cx).expect("the bundled themes parse");
        ui::bind_keys(cx);
        super::diff_viewer::bind_keys(cx);
    });
    let lines = (1..=20u32)
        .map(|i| (None, Some(i), LineKind::Added, format!("fn line_{i}() {{}}")))
        .collect();
    let viewer = cx.update(|cx| cx.new(|cx| DiffViewer::new("/r/a.rs", lines, Vec::new(), cx)));
    let page = cx.update(|cx| cx.new(|_| Page { viewer, field: None }));
    let (_, vcx) =
        cx.add_window_view(move |window, cx| ui::window_root(page.clone().into(), window, cx));
    vcx.simulate_resize(size(px(1000.), px(700.)));
    vcx.run_until_parked();
    let first = vcx.debug_bounds("diff-viewer-text-0").expect("control: line 1");
    let control = copied_after_drag_from_point(vcx, point(first.left() + px(1.), first.center().y));
    assert!(control.contains("fn line_1"), "control: a drag from line 1 selects: {control:?}");
    for from in ["button", "field"] {
        let got = copied_after_drag(vcx, from);
        assert_eq!(got, "nothing copied", "a drag from the {from} selected diff text");
    }
}

fn copied_after_drag_from_point(vcx: &mut VisualTestContext, start: gpui::Point<gpui::Pixels>) -> String {
    let fourth = vcx
        .debug_bounds("diff-viewer-text-3")
        .expect("control: line 4 is drawn");
    let to = point(fourth.right() - px(2.), fourth.center().y);
    vcx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    vcx.run_until_parked();
    vcx.update(ui::selection::copy);
    vcx.update(|_, cx| cx.read_from_clipboard().and_then(|c| c.text()))
        .unwrap_or_default()
}
