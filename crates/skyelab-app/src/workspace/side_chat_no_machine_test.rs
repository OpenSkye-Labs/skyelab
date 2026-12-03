//! #260 item 6: a side chat runs in its thread's folder and on its machine, so its footer offers no machine switcher
//! (and so no "…" for it either). The thread's own footer keeps its machine (`composer_footer_overflow_test.rs`).

use super::side_chat_account_cut_test::{by, side_chat};
use crate::workspace::worktree_thread_test::fixture;
use gpui::px;

#[gpui::test]
fn a_side_chats_footer_has_no_machine_chip(cx: &mut gpui::TestAppContext) {
    let mut f = fixture();
    // A wide dock: room for every chip, so a missing one is left out on purpose, not for room.
    let (_ws, id, cx) = side_chat(&mut f, px(1940.), px(600.), cx);
    assert!(
        by(cx, "footer-account", id).is_some(),
        "precondition: the side chat's footer is drawn"
    );
    assert!(
        by(cx, "footer-machine", id).is_none(),
        "the side chat's footer draws a machine chip"
    );
    assert!(
        by(cx, "footer-more", id).is_none(),
        "the side chat's footer draws a \"…\""
    );
}
