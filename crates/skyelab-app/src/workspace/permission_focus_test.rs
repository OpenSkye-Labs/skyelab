//! #210: answering a permission card from the keyboard leaves the focus on the composer (T3's `focusComposer` after
//! an approval), or on the next waiting card's first button, never on nothing.

use super::focus_rig::{named, press_until};
use super::thread_model::Item;
use super::worktree_thread_test::{fixture, open_thread_with, wait_until};
use gpui::{Focusable as _, TestAppContext};

#[cfg(unix)] // the fake agent is a shell script
#[gpui::test]
fn allow_for_this_thread_from_the_keyboard_lands_on_the_composer(cx: &mut TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread_with(&f, true, cx);
    thread.update(cx, |t, _| t.mode = skyelab_agent::Mode::Default); // Full access would skip the ask
    super::threads_test::resume::send_text(&thread, "permit", cx);
    wait_until(cx, "the permission card", |cx| {
        thread.read_with(cx, |t, _| t.items.iter().any(|i| matches!(i, Item::Approval(a) if a.decision.is_none())))
    });
    thread.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    press_until(cx, "shift-tab", |n| n == "Allow for this thread");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(named(cx), "Message prompt", "the focus didn't go back to the composer");
}

#[cfg(unix)]
#[gpui::test]
fn with_a_second_card_waiting_the_focus_goes_to_it(cx: &mut TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread_with(&f, true, cx);
    thread.update(cx, |t, _| t.mode = skyelab_agent::Mode::Default);
    super::threads_test::resume::send_text(&thread, "permit queue", cx);
    wait_until(cx, "the first card", |cx| {
        thread.read_with(cx, |t, _| t.items.iter().any(|i| matches!(i, Item::Approval(a) if a.decision.is_none())))
    });
    thread.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    press_until(cx, "shift-tab", |n| n == "Allow for this thread");
    cx.simulate_keystrokes("enter");
    wait_until(cx, "the queued card", |cx| {
        thread.read_with(cx, |t, _| {
            t.items.iter().filter(|i| matches!(i, Item::Approval(_))).count() >= 2
        })
    });
    let name = named(cx);
    assert!(
        name.starts_with("Allow") || name.starts_with("Deny"),
        "the focus isn't on the waiting card's first button: {name:?}"
    );
}

#[cfg(unix)]
#[gpui::test]
fn a_side_chat_answer_lands_on_its_own_composer(cx: &mut TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread_with(&f, true, cx);
    super::side_chat::follow_test::with_side_chat(&ws, &thread, cx);
    let side = ws.read_with(cx, |ws, cx| ws.side_chats[0].read(cx).view.clone());
    side.update(cx, |t, _| t.mode = skyelab_agent::Mode::Default);
    super::threads_test::resume::send_text(&side, "permit", cx);
    wait_until(cx, "the side chat's card", |cx| {
        side.read_with(cx, |t, _| t.items.iter().any(|i| matches!(i, Item::Approval(a) if a.decision.is_none())))
    });
    side.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    press_until(cx, "shift-tab", |n| n == "Deny");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(named(cx), "Message prompt");
    let in_side = side.update_in(cx, |t, window, cx| t.prompt.read(cx).focus_handle(cx).is_focused(window));
    assert!(in_side, "the focus landed in the main thread's composer, not the side chat's");
}
