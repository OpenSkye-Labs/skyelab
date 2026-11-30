//! T3's floating composer: what sits under the timeline (the working line, banners, asks, the composer) floats over
//! its bottom, and the timeline runs under it. GPUI has no backdrop blur, so where T3 blurs the text behind its glass,
//! a fade dissolves the text into the page just above the stack (`fade`, which the timeline draws under its Scroll
//! to end pill) and the page is solid behind it. A blur, if GPUI ever gains one, replaces `surface` alone.

use super::chat_lane::Widths;
use crate::ui::ActiveTheme as _;
use gpui::{AnyElement, App, EntityId, Hsla, IntoElement, Pixels, WindowId, div, prelude::*, px};

/// Each window's stack height (one thread view can draw in several windows).
pub(super) type Heights = Widths;

/// How tall the fade above the stack is.
pub(super) const FADE_H: Pixels = px(28.);

/// The room the timeline keeps under its last row in `window`: the stack, and the fade above it, which the last row
/// rests clear of.
pub(super) fn inset(heights: &Heights, window: WindowId) -> Pixels {
    heights.borrow().get(&window).copied().unwrap_or_default() + FADE_H
}

/// The stack's height in `window`: where Scroll to end sits above.
pub(super) fn height(heights: &Heights, window: WindowId) -> Pixels {
    heights.borrow().get(&window).copied().unwrap_or_default()
}

/// The page under the stack and the fade above it.
fn surface(page: Hsla) -> (gpui::Background, Hsla) {
    (
        gpui::linear_gradient(
            180.,
            gpui::linear_color_stop(page.opacity(0.), 0.),
            gpui::linear_color_stop(page, 1.),
        ),
        page,
    )
}

/// The fade above a stack `stack` tall, drawn by the timeline over its rows and under its Scroll to end pill. It takes
/// no pointer.
pub(super) fn fade(stack: Pixels, cx: &App) -> gpui::Div {
    div()
        .absolute()
        .bottom(stack)
        .left_0()
        .right_0()
        .h(FADE_H)
        .bg(surface(cx.theme().background).0)
}

/// `stack` (a column of `max_w` controls) floated over the bottom of the timeline area, inside the lane `start`/`end`.
/// Only the column takes the pointer: the fade and the page beside the column let clicks and the wheel through to the
/// timeline. Its height is stored for `window` and redraws `view` when it changes.
pub(super) fn float(
    stack: AnyElement,
    (start, end, pad): (Pixels, Pixels, Pixels),
    (heights, window, view): (Heights, WindowId, EntityId),
    cx: &App,
) -> impl IntoElement {
    let page = surface(cx.theme().background).1;
    let measure = gpui::canvas(
        move |bounds, _, cx| {
            let h = bounds.size.height;
            let old = heights.borrow_mut().insert(window, h).unwrap_or_default();
            if (old - h).abs() > px(0.5) {
                cx.defer(move |cx| cx.notify(view));
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_full();
    div()
        .absolute()
        .bottom_0()
        .left_0()
        .right_0()
        .pl(start)
        .pr(end)
        .child(
            div()
                .relative()
                .bg(page)
                // The page hides the rows under it, so presses there must not reach them; the wheel still scrolls.
                .block_mouse_except_scroll()
                .px(pad)
                .pb_4()
                .flex()
                .justify_center()
                .child(
                    gpui::div()
                        .debug_selector(|| "composer-stack".into())
                        .w_full()
                        .max_w(crate::ui::CHAT_MAX_W)
                        .flex()
                        .flex_col()
                        .items_center()
                        .occlude()
                        .child(stack),
                )
                .child(measure),
        )
}
