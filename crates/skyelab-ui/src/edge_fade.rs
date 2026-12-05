//! The cue every sideways scroller draws (#179, #199; T3's `scrollFade`): a gradient over each edge that hides content,
//! from the scroller's background to transparent, no wider than what hides there. Visual only: no id, role or
//! listener, so the accessibility tree and the mouse see the content under it. The widths are the `ScrollHandle`'s
//! last layout; a scroll set during layout (a new active tab, a resize) is seen by a paint-time check, which asks for
//! one more frame when the fades drawn are stale.

use gpui::{
    AnyElement, Div, Hsla, InteractiveElement as _, IntoElement as _, ParentElement as _, Pixels,
    ScrollHandle, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

/// The widest a fade draws over hidden content (T3's 1.5 rem).
pub const EDGE_FADE: Pixels = px(24.);

/// How wide the left and right fades draw: up to [`EDGE_FADE`] of what hides past each edge, plus `past` (an edge
/// item's padding, which a fade must reach beyond to dim anything, #186); 0 where nothing hides.
pub fn widths(scroll: &ScrollHandle, past: Pixels) -> (Pixels, Pixels) {
    let (gone, max) = (-scroll.offset().x, scroll.max_offset().x);
    let fade = |hidden: Pixels| {
        if hidden > px(0.5) {
            hidden.min(EDGE_FADE) + past
        } else {
            px(0.)
        }
    };
    (fade(gone), fade(max - gone))
}

/// The left and right fades over a scroller `scroll` tracks (absolute, full height, at each edge: place them in a
/// `relative` box around it), in `color`, and the paint-time check that redraws the current view when they are stale.
pub fn edge_fades(
    scroll: &ScrollHandle,
    past: Pixels,
    color: Hsla,
    window: &Window,
) -> (Option<Div>, Option<Div>, AnyElement) {
    let (left, right) = widths(scroll, past);
    let fade = |width: Pixels, at_left: bool| {
        let (from, to) = if at_left { (1., 0.) } else { (0., 1.) };
        (width > px(0.)).then(|| {
            div()
                .absolute()
                .top_0()
                .h_full()
                .w(width)
                .map(|d| if at_left { d.left_0() } else { d.right_0() })
                .bg(gpui::linear_gradient(
                    90.,
                    gpui::linear_color_stop(color.opacity(from), 0.),
                    gpui::linear_color_stop(color.opacity(to), 1.),
                ))
        })
    };
    let check = stale_check(scroll, (left, right), move |s| widths(s, past), window);
    (fade(left, true), fade(right, false), check)
}

/// The tallest a top or bottom fade draws: two [`EDGE_FADE`]s, so it dims the last row it cuts even when the edge
/// falls in the gap between groups (a 24 px fade at 900 × 720 covered only the Settings nav's empty gap, #254).
pub const VERTICAL_FADE: Pixels = px(48.);

/// How tall the top and bottom fades draw: up to [`VERTICAL_FADE`] of what hides past each edge; 0 where nothing hides.
pub fn heights(scroll: &ScrollHandle) -> (Pixels, Pixels) {
    let (gone, max) = (-scroll.offset().y, scroll.max_offset().y);
    let fade = |hidden: Pixels| {
        if hidden > px(0.5) {
            hidden.min(VERTICAL_FADE)
        } else {
            px(0.)
        }
    };
    (fade(gone), fade(max - gone))
}

/// [`edge_fades`] for a vertical scroller (a Settings column cut at the window's foot, #254): the top and bottom fades
/// (absolute, full width) and the same paint-time check.
pub fn vertical_fades(
    scroll: &ScrollHandle,
    color: Hsla,
    window: &Window,
) -> (Option<Div>, Option<Div>, AnyElement) {
    let (top, bottom) = heights(scroll);
    let fade = |height: Pixels, at_top: bool| {
        let (from, to) = if at_top { (1., 0.) } else { (0., 1.) };
        (height > px(0.)).then(|| {
            div()
                .absolute()
                .left_0()
                .w_full()
                .h(height)
                .map(|d| if at_top { d.top_0() } else { d.bottom_0() })
                .bg(gpui::linear_gradient(
                    180.,
                    gpui::linear_color_stop(color.opacity(from), 0.),
                    gpui::linear_color_stop(color.opacity(to), 1.),
                ))
        })
    };
    let check = stale_check(scroll, (top, bottom), heights, window);
    (fade(top, true), fade(bottom, false), check)
}

/// `scroller` (a column that tracks `scroll`) in a box that fills the rest of its column, with [`vertical_fades`] in
/// `color` at its edges and the overlay [`crate::Scrollbar`] (shown as the system's "Show scroll bars" says): a
/// fade alone read as content clipped by the edge (#286). Tests find the fades as `{name}-fade-top` and
/// `{name}-fade-bottom`; `name` also keys the bar's state, so two scrollers drawn at once (the Settings nav and page)
/// each keep their own.
pub fn with_vertical_fades(
    scroller: impl gpui::IntoElement,
    scroll: &ScrollHandle,
    color: Hsla,
    name: &'static str,
    window: &Window,
) -> Div {
    let (top, bottom, check) = vertical_fades(scroll, color, window);
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .child(scroller)
        .children(top.map(|d| d.debug_selector(move || format!("{name}-fade-top"))))
        .children(bottom.map(|d| d.debug_selector(move || format!("{name}-fade-bottom"))))
        // Over the fades, so they never dim the thumb.
        .child(
            div()
                .id(name)
                .absolute()
                .inset_0()
                .child(crate::Scrollbar::vertical(scroll)),
        )
        .child(check)
}

/// A paint-time check that redraws the current view when `measure` no longer gives the `drawn` fades.
fn stale_check(
    scroll: &ScrollHandle,
    drawn: (Pixels, Pixels),
    measure: impl Fn(&ScrollHandle) -> (Pixels, Pixels) + 'static,
    window: &Window,
) -> AnyElement {
    let (scroll, view) = (scroll.clone(), window.current_view());
    gpui::canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let (a, b) = measure(&scroll);
            // Within a hair: a sub-pixel wobble must not ask for a frame every frame.
            if (a - drawn.0).abs() > px(0.01) || (b - drawn.1).abs() > px(0.01) {
                window.on_next_frame(move |_, cx| cx.notify(view));
            }
        },
    )
    .absolute()
    .size_0()
    .into_any_element()
}

/// A fade over the right [`EDGE_FADE`] of a one-line text cut at its box's right edge (a diff line too long for its
/// pane, #211), in `color`: what is under the text. Place it in a `relative` box the text fills. It shapes `text` at
/// paint, in the style the box gives it, and draws only when the text is wider than the box.
pub fn cut_fade(text: gpui::SharedString, color: Hsla) -> AnyElement {
    gpui::canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let style = window.text_style();
            let size = style.font_size.to_pixels(window.rem_size());
            let run = style.to_run(text.len());
            let width = window
                .text_system()
                .shape_line(text.clone(), size, &[run], None)
                .width;
            if width <= bounds.size.width + px(0.5) {
                return;
            }
            let fade = EDGE_FADE.min(bounds.size.width);
            window.paint_quad(gpui::fill(
                gpui::Bounds::new(
                    gpui::point(bounds.right() - fade, bounds.top()),
                    gpui::size(fade, bounds.size.height),
                ),
                gpui::linear_gradient(
                    90.,
                    gpui::linear_color_stop(color.opacity(0.), 0.),
                    gpui::linear_color_stop(color, 1.),
                ),
            ));
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// The fade over a vertical list's bottom [`EDGE_FADE`] while rows sit below it, so the row its edge cuts fades out
/// instead of stopping mid-line (#253, the sidebar; T3's `scrollFade`), in `color`: what is under the list. Place it
/// in a `relative` box around the list. Visual only, like [`edge_fades`], with the same paint-time check: a scroll
/// redraws the current view when the fade drawn is stale.
pub fn list_bottom_fade(list: &gpui::ListState, color: Hsla, window: &Window) -> AnyElement {
    // Not `is_scrolled_to_end`: it knows nothing while rows below are unmeasured, as a long list's always are.
    let more = |list: &gpui::ListState| {
        let last = list.item_count().checked_sub(1);
        // Before its first layout the list knows no rows below: guessing "more" there redraws every new view once.
        let laid_out = list.viewport_bounds().size.height > px(0.);
        laid_out
            && last.is_some_and(|ix| {
                list.bounds_for_item(ix)
                    .is_none_or(|b| b.bottom() > list.viewport_bounds().bottom() + px(0.5))
            })
    };
    let shown = more(list);
    let (list, view) = (list.clone(), window.current_view());
    let check = gpui::canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            if more(&list) != shown {
                window.on_next_frame(move |_, cx| cx.notify(view));
            }
        },
    )
    .absolute()
    .size_0();
    div()
        .absolute()
        .left_0()
        .right_0()
        .bottom_0()
        .h(EDGE_FADE)
        .when(shown, |d| {
            d.debug_selector(|| "list-bottom-fade".into())
                .bg(gpui::linear_gradient(
                    180.,
                    gpui::linear_color_stop(color.opacity(0.), 0.),
                    gpui::linear_color_stop(color, 1.),
                ))
        })
        .child(check)
        .into_any_element()
}
