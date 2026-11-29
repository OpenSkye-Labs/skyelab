//! #42: an open details card sits beside the chat whenever the chat keeps 640 px (T3's lane): the chat column moves
//! and narrows to end left of the card, and a click in the chat keeps the card. Below that the card is a popover over
//! the chat, which keeps its place.

use super::script_form_fit::by_id;
use super::*;
use crate::ui::dock::DockPlacement;
use crate::workspace::layout::ToggleThreadDetails;
use gpui::{Modifiers, px, size};

/// Resizes the window so the center (thread page) is `center` wide.
fn center_at(ws: &Entity<Workspace>, center: f32, cx: &mut VisualTestContext) {
    let left = ws.read_with(cx, |ws, cx| ws.dock_width(DockPlacement::Left, cx));
    cx.simulate_resize(size(crate::ui::RAIL_W + left + px(center), px(900.)));
    cx.run_until_parked();
}

#[gpui::test]
fn the_chat_makes_room_for_the_card_down_to_640(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    type_and_send(&thread, cx);
    wait_done(&thread, cx);
    let covers = |cx: &mut VisualTestContext| {
        ws.update_in(cx, |ws, window, cx| ws.card_covers_chat(window, cx))
    };

    center_at(&ws, 1100., cx);
    let closed = by_id(cx, "composer-card").expect("composer");
    let reply_closed = by_id(cx, "reply-text").expect("the reply");
    cx.dispatch_action(ToggleThreadDetails);
    cx.run_until_parked();
    assert!(!covers(cx), "POPOVER_TOO_SOON: a 1100 px chat area keeps the card beside the chat");
    let card = cx.debug_bounds("thread-details-card").expect("card");
    let open = by_id(cx, "composer-card").expect("composer");
    assert!(
        open.right() <= card.left(),
        "CHAT_UNDER_CARD: the chat {open:?} runs under the card {card:?}"
    );
    assert!(open.size.width >= px(640.), "CHAT_TOO_NARROW: {open:?}");
    let reply = by_id(cx, "reply-text").expect("the reply");
    assert!(
        reply.right() <= card.left(),
        "TIMELINE_UNDER_CARD: the messages {reply:?} still run under the card {card:?}"
    );
    assert!(reply.right() <= reply_closed.right(), "the timeline moves with the composer");
    assert!(open.size.width <= closed.size.width, "the chat only narrows");
    cx.simulate_click(open.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("thread-details-card").is_some(),
        "INLINE_CLOSED: beside the chat it stays open while you work"
    );
    cx.dispatch_action(ToggleThreadDetails);
    cx.run_until_parked();
    assert_eq!(
        by_id(cx, "composer-card"),
        Some(closed),
        "LANE_KEPT: closing the card puts the chat back"
    );

    // Too narrow for 640 px beside the card: a popover over the chat, which stays where it was.
    center_at(&ws, 900., cx);
    let closed = by_id(cx, "composer-card").expect("composer");
    let reply_closed = by_id(cx, "reply-text").expect("the reply");
    cx.dispatch_action(ToggleThreadDetails);
    cx.run_until_parked();
    assert!(covers(cx), "a 900 px chat area makes the card a popover");
    assert_eq!(by_id(cx, "composer-card"), Some(closed), "POPOVER_MOVED_CHAT");
    assert_eq!(by_id(cx, "reply-text"), Some(reply_closed), "POPOVER_MOVED_TIMELINE");
}
