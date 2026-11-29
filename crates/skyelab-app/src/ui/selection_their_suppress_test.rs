//! Own UI kit 8g-1, criterion 3 for gpui-base's own controls (gpui-component's inputs and code editor): they suppress
//! a press through gpui-base alone, and that press must start no selection on ours either.

use super::selection_rig::{at, column, drag, ours, ours_selected, window};
use gpui::{InteractiveElement as _, IntoElement as _, Styled as _, TestAppContext, div, px};

#[gpui::test]
fn a_press_gpui_base_suppressed_starts_no_selection_in_ours(cx: &mut TestAppContext) {
    let vcx = window(cx, |_, _| {
        column(vec![
            div()
                .debug_selector(|| "their-control".into())
                .h(px(30.))
                .w(px(120.))
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                    gpui_base::GlobalState::suppress_text_selection(cx)
                })
                .into_any_element(),
            ours("text", "Text below their control"),
        ])
    });
    let (from, to) = (at(vcx, "their-control", 0.5, 0.5), at(vcx, "text", 0.95, 0.5));
    drag(vcx, from, to);
    assert_eq!(ours_selected(vcx), "", "their control's press selected our text");
}
