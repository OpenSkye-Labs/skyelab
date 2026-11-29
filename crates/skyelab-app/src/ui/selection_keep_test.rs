//! Own UI kit, stage 8g-1, criterion 4: a press on a `.keep_selection(id)` region (the composer's Quote button) keeps
//! the selection on either engine, and `ui::selection::selected_text` still reads it; any other press clears it.

use super::selection::KeepSelection as _;
use super::selection_rig::{at, column, drag, ours, theirs, window};
use gpui::{
    AnyElement, InteractiveElement as _, IntoElement as _, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, TestAppContext, VisualTestContext, div, px,
};

fn keeper(keep: bool) -> AnyElement {
    let region = div()
        .id("keeper")
        .debug_selector(|| "keeper".into())
        .w(px(80.))
        .h(px(24.))
        .on_click(|_, _, _| {});
    if keep {
        region.keep_selection("keeper-keep").into_any_element()
    } else {
        region.into_any_element()
    }
}

fn selected(vcx: &mut VisualTestContext) -> String {
    vcx.update(super::selection::selected_text)
}

fn press_keeper(vcx: &mut VisualTestContext) {
    let p = at(vcx, "keeper", 0.5, 0.5);
    super::selection_rig::click(vcx, p, 1, false);
}

fn case(
    cx: &mut TestAppContext,
    engine: fn(&'static str, &'static str) -> AnyElement,
    keep: bool,
) -> String {
    let vcx = window(cx, move |_, _| {
        column(vec![engine("text", "Some text to quote"), keeper(keep)])
    });
    let (from, to) = (at(vcx, "text", 0.02, 0.5), at(vcx, "text", 0.98, 0.5));
    drag(vcx, from, to);
    assert!(
        selected(vcx).contains("quote"),
        "the drag selected the text"
    );
    press_keeper(vcx);
    selected(vcx)
}

#[gpui::test]
fn a_keep_region_keeps_our_selection(cx: &mut TestAppContext) {
    assert!(case(cx, ours, true).contains("quote"));
    assert_eq!(
        case(cx, ours, false),
        "",
        "without the region the press clears ours"
    );
}

#[gpui::test]
fn a_keep_region_keeps_their_selection(cx: &mut TestAppContext) {
    assert!(case(cx, theirs, true).contains("quote"));
    assert_eq!(
        case(cx, theirs, false),
        "",
        "without the region the press clears theirs"
    );
}
