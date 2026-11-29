use gpui::{App, Bounds, Div, IntoElement, Pixels, Styled as _, Window, canvas, div};

/// A row whose children center on the cross axis.
pub fn h_flex() -> Div {
    div().flex().flex_row().items_center()
}

/// A column whose children stretch across it.
pub fn v_flex() -> Div {
    div().flex().flex_col()
}

/// A child that paints nothing and calls `callback` at prepaint with its parent's box inside the border.
pub fn on_prepaint(
    callback: impl FnOnce(Bounds<Pixels>, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    canvas(callback, |_, _, _, _| {})
        // Without an inset, an absolute child starts after the padding but is still sized to the padding box,
        // overhanging the far edges.
        .absolute()
        .top_0()
        .left_0()
        .size_full()
}
