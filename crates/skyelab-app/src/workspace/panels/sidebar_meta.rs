//! Sizing the names on a sidebar row's meta line (#104).

use crate::ui;
use gpui::Styled as _;

/// `text`'s width on a meta line (+1 px for rounding, `docs/gpui/fitting.md`).
pub(super) fn meta_width(text: &str, window: &gpui::Window) -> gpui::Pixels {
    let style = window.text_style();
    let size = ui::META.to_pixels(window.rem_size());
    window
        .text_system()
        .shape_line(
            text.to_owned().into(),
            size,
            &[style.to_run(text.len())],
            None,
        )
        .width
        + gpui::px(1.)
}

/// The meta line's names (#104): each starts at its full width (`fixed`, an icon, plus its `text`), and a crowded line
/// takes room from the account chip first ([`gives_way`]), then from the names by `shrink`, never below `floor` of
/// text (or its whole text when shorter). The project shrinks least, so two projects that share a start stay apart.
pub(super) fn shares_line(
    el: gpui::Div,
    fixed: gpui::Pixels,
    text: gpui::Pixels,
    shrink: f32,
    floor: gpui::Pixels,
) -> gpui::Div {
    el.flex_basis(fixed + text)
        .flex_shrink(shrink)
        .min_w(fixed + text.min(floor))
        .max_w(fixed + text)
}

/// The account chip on a crowded meta line: it gives way before the names, down to its dot and a few letters.
pub(super) fn gives_way(el: gpui::Div) -> gpui::Div {
    el.flex_shrink(1000.).min_w(gpui::px(32.))
}

/// The branch's icon (`size_3`) and its gap (`gap_0p5`): its own room, so only the names split the line.
pub(super) fn branch_icon_width(window: &gpui::Window) -> gpui::Pixels {
    gpui::rems(0.75 + 0.125).to_pixels(window.rem_size())
}
