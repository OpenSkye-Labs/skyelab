//! Acceptance (#261): after the first send the footer's checkout says where the thread runs in a word ("Local"), not
//! a bare folder icon, at the reporter's 1940 x 1290 window with the context meter real Claude reports.

use super::worktree_thread_test::{fixture, open_thread, send, wait_until};
use crate::ui::test_support::snapshots;
use gpui::{px, size};

#[gpui::test]
fn the_checkout_says_local_at_the_reporters_window(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread(&f, cx);
    cx.simulate_resize(size(px(1940.), px(1290.)));
    send(cx);
    wait_until(cx, "the thread", |cx| thread.read_with(cx, |t, _| t.thread.is_some()));
    super::side_chat_account_cut_test::with_meter(&thread, cx);
    super::side_chat_account_cut_test::assert_meter_drew(thread.entity_id(), cx);
    // A second frame: the first measures the row.
    super::shown_text::clear();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let drawn: Vec<_> = super::shown_text::shown("footer-checkout-text")
        .into_iter()
        .map(|(t, _)| t)
        .collect();
    assert_eq!(drawn, ["Local"], "BARE_CHECKOUT_ICON: the checkout drew {drawn:?}");
    let named = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .any(|s| s.label() == Some("Checkout: Local"));
    assert!(named, "the checkout is named by its word");
}

/// With a long branch and the meter (the live check's footer), the branch gives way to its floor before the
/// checkout's word does, at both reporter windows.
#[gpui::test]
fn the_checkout_keeps_its_word_beside_a_long_branch(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread(&f, cx);
    send(cx);
    wait_until(cx, "the thread", |cx| thread.read_with(cx, |t, _| t.thread.is_some()));
    super::side_chat_account_cut_test::with_meter(&thread, cx);
    for (w, h) in [(1940., 1290.), (900., 720.)] {
        cx.simulate_resize(size(px(w), px(h)));
        thread.update(cx, |t, cx| {
            t.composer.footer.branch = Some("feature/orbit-planner-export".into());
            cx.notify();
        });
        cx.run_until_parked();
        super::shown_text::clear();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let drawn: Vec<_> = super::shown_text::shown("footer-checkout-text")
            .into_iter()
            .map(|(t, _)| t)
            .collect();
        assert_eq!(drawn, ["Local"], "BARE_CHECKOUT_ICON at {w} x {h}: {drawn:?}");
    }
}
