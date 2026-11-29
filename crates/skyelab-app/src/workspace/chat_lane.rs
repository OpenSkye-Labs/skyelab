//! Where the chat column goes while the thread details card is open (T3's `resolveChatCanvasLayout` and
//! `resolveThreadDetailsCardLayout`): beside the card whenever the chat keeps [`MIN_CHAT`], else the card is a popover
//! over a chat that doesn't move.

use crate::ui;
use gpui::{EntityId, IntoElement, Pixels, Styled as _, WindowId, px};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

/// The floating card's width (it holds the project script form).
pub(super) const CARD_W: Pixels = px(320.);
/// Its gap from the thread page's right and bottom edges.
pub(super) const CARD_GAP: Pixels = px(12.);
/// The room between the chat column and the card (T3's `DETAILS_CARD_CLEARANCE`).
const CLEARANCE: Pixels = px(32.);
/// The narrowest chat the card may sit beside (T3's `minChatWidth`).
pub(super) const MIN_CHAT: Pixels = px(640.);
/// The side padding every chat row has (`px_6`); the page's own padding is this plus the lane.
pub(super) const PAD: Pixels = px(24.);

/// Extra padding for the thread page's rows, so their centered column (at most `CHAT_MAX_W`) lands in the lane.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Lane {
    pub start: Pixels,
    pub end: Pixels,
}

/// Whether a thread page `width` wide keeps the card beside the chat (inline) rather than over it (a popover).
pub(super) fn fits(width: Pixels) -> bool {
    width - CARD_W - CARD_GAP - CLEARANCE - PAD >= MIN_CHAT
}

/// The lane for a page `width` wide: none with the card closed or a popover; else the column keeps its centered
/// place when it clears the card, or moves left and narrows (never under `MIN_CHAT`) to end `CLEARANCE` before it.
pub(super) fn lane(width: Pixels, card_open: bool) -> Lane {
    if !card_open || !fits(width) {
        return Lane::default();
    }
    let centered = ui::CHAT_MAX_W.min(width - PAD * 2.);
    let lane_right = width - CARD_W - CARD_GAP - CLEARANCE;
    let w = centered.min(lane_right - PAD);
    let left = ((width - w) / 2.).min(lane_right - w).max(PAD);
    if w == centered && left == (width - w) / 2. {
        return Lane::default();
    }
    Lane {
        start: left - PAD,
        end: width - left - w - PAD,
    }
}

/// A thread page's width in each window that shows it: one view can be on screen in two windows of different widths.
pub(super) type Widths = Rc<RefCell<HashMap<WindowId, Pixels>>>;

/// Stores the page's width in `window`'s slot each frame (`docs/gpui/fitting.md`); the page draws with last frame's,
/// so a width that moves this window's lane redraws `view` once. Another window's width never moves this one's lane.
pub(super) fn measure(
    widths: Widths,
    window: WindowId,
    card_open: bool,
    view: EntityId,
) -> impl IntoElement {
    gpui::canvas(
        move |bounds, _, cx| {
            let old = widths
                .borrow_mut()
                .insert(window, bounds.size.width)
                .unwrap_or_default();
            if lane(old, card_open) != lane(bounds.size.width, card_open) {
                cx.defer(move |cx| cx.notify(view));
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The column a page `width` wide draws with `lane`: (left, width).
    fn column(width: f32, lane: Lane) -> (f32, f32) {
        let inner = px(width) - lane.start - lane.end - PAD * 2.;
        let w = inner.min(ui::CHAT_MAX_W);
        let left = lane.start + PAD + (inner - w) / 2.;
        (f32::from(left), f32::from(w))
    }

    #[test]
    fn the_chat_keeps_640_beside_the_card_or_the_card_floats() {
        // 640 + 24 + 32 + 320 + 12 = 1028: the narrowest page with the card beside the chat.
        assert!(fits(px(1028.)) && !fits(px(1027.)));
        assert_eq!(lane(px(1100.), false), Lane::default(), "closed: no lane");
        assert_eq!(
            lane(px(900.), true),
            Lane::default(),
            "a popover moves nothing"
        );

        let (left, w) = column(1100., lane(px(1100.), true));
        let card_left = 1100. - 320. - 12.;
        assert!(
            left + w <= card_left - 32. + 0.01,
            "ends clear of the card: {left} + {w}"
        );
        assert!(w >= 640., "{w}");
        assert!(left >= 24. - 0.01, "{left}");

        // Wide enough that the centered column already clears the card: it stays put.
        assert_eq!(lane(px(1900.), true), Lane::default());
        // Between: the full-width column only moves left.
        let (left, w) = column(1300., lane(px(1300.), true));
        assert_eq!(w, f32::from(ui::CHAT_MAX_W));
        assert!(
            left < (1300. - w) / 2. && left + w <= 1300. - 364. + 0.01,
            "{left}"
        );
    }
}
