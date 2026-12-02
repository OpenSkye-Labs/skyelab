//! A box whose content depends on its own width, decided in the frame that lays it out: a narrow pane stacks, a wide
//! one sits side by side. Measuring at paint and switching the next frame drew the wrong layout once (#213).

use gpui::{AnyElement, App, AvailableSpace, Canvas, Pixels, Window, canvas};

/// A box (style it like any element: `flex_1`, `size_full`) whose content `build` makes from the box's laid-out
/// width. `build` runs at prepaint, so it can't take a `Context`: update the view through its entity.
pub fn by_width(
    build: impl FnOnce(Pixels, &mut Window, &mut App) -> AnyElement + 'static,
) -> Canvas<AnyElement> {
    canvas(
        move |bounds, window, cx| {
            let mut el = build(bounds.size.width, window, cx);
            el.layout_as_root(bounds.size.map(AvailableSpace::Definite), window, cx);
            el.prepaint_at(bounds.origin, window, cx);
            el
        },
        |_, mut el, window, cx| el.paint(window, cx),
    )
}
