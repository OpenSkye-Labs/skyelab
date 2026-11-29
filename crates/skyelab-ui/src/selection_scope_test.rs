//! Own UI kit, stage 8g-1, criterion 6: a drag that starts in a dialog's text and moves out over the page selects
//! only dialog text, never the page text behind the dialog.

use super::selection_rig::{at, bounds, column, drag, ours, ours_selected, window};
use crate as ui;
use gpui::{IntoElement as _, ParentElement as _, Styled as _, TestAppContext, point, px};

#[gpui::test]
fn a_drag_from_a_dialog_never_selects_the_page_behind(cx: &mut TestAppContext) {
    let vcx = window(cx, |_, _| {
        column(vec![
            ours("page-top", "Page text above the dialog"),
            gpui::div().h(px(400.)).into_any_element(),
            ours("page-bottom", "Page text below the dialog"),
        ])
    });
    vcx.update(|window, cx| {
        ui::open_dialog(window, cx, |dialog, _, _| {
            dialog
                .title("Details")
                .w(px(320.))
                .child(ours("in-dialog", "Text inside the dialog"))
        })
    });
    vcx.run_until_parked();
    let from = at(vcx, "in-dialog", 0.05, 0.5);
    let below = bounds(vcx, "page-bottom");
    drag(vcx, from, point(below.left() + px(40.), below.center().y));
    let got = ours_selected(vcx);
    assert!(
        got.contains("dialog"),
        "the drag selected dialog text: {got:?}"
    );
    assert!(
        !got.contains("Page text"),
        "the drag selected page text behind: {got:?}"
    );
}
