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

/// T3's row layout for the meta line's names (#104): they split a crowded line evenly and give back what they don't
/// need (an equal grow from a basis of only their `fixed` part, an icon, capped at that plus their `text`), so a
/// short branch stays whole beside a long project and neither is cut to a stub. The grow outweighs the spacer's,
/// which gets only what the names leave.
pub(super) fn shares_line(el: gpui::Div, fixed: gpui::Pixels, text: gpui::Pixels) -> gpui::Div {
    el.flex_basis(fixed)
        .flex_grow(100.)
        .flex_shrink(1.)
        .min_w_0()
        .max_w(fixed + text)
}

/// The branch's icon (`size_3`) and its gap (`gap_0p5`): its own room, so only the names split the line.
pub(super) fn branch_icon_width(window: &gpui::Window) -> gpui::Pixels {
    gpui::rems(0.75 + 0.125).to_pixels(window.rem_size())
}
