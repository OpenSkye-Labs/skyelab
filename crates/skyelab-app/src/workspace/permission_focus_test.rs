//! #210: answering a permission card from the keyboard leaves the focus on the composer (T3's `focusComposer` after
//! an approval), or on the next waiting card's first button, never on nothing.

use super::focus_rig::{named, press, press_until};
use super::thread_model::Item;
use super::worktree_thread_test::{fixture, open_thread_with, wait_until};
use gpui::{Focusable as _, TestAppContext};

#[cfg(unix)] // the fake agent is a shell script
#[gpui::test]
fn allow_for_this_thread_from_the_keyboard_lands_on_the_composer(cx: &mut TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread_with(&f, true, cx);
    cx.update(|window, _| window.activate_window()); // the keys come from the window in use
    thread.update(cx, |t, _| t.mode = skyelab_agent::Mode::Default); // Full access would skip the ask
    super::threads_test::resume::send_text(&thread, "permit", cx);
    wait_until(cx, "the permission card", |cx| {
        thread.read_with(cx, |t, _| t.items.iter().any(|i| matches!(i, Item::Approval(a) if a.decision.is_none())))
    });
    thread.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    press_until(cx, "shift-tab", |n| n == "Allow for this thread");
    press(cx, "enter");
    cx.run_until_parked();
    assert_eq!(named(cx), "Message prompt", "the focus didn't go back to the composer");
}

#[cfg(unix)]
#[gpui::test]
fn with_a_second_card_waiting_the_focus_goes_to_it(cx: &mut TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread_with(&f, true, cx);
    cx.update(|window, _| window.activate_window()); // the keys come from the window in use
    thread.update(cx, |t, _| t.mode = skyelab_agent::Mode::Default);
    // Two asks waiting at once, as parallel tool calls make them.
    super::threads_test::resume::send_text(&thread, "permit two", cx);
    wait_until(cx, "both cards", |cx| {
        thread.read_with(cx, |t, _| {
            t.items.iter().filter(|i| matches!(i, Item::Approval(a) if a.decision.is_none())).count() == 2
        })
    });
    thread.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    press_until(cx, "shift-tab", |n| n == "Allow for this thread");
    press(cx, "enter");
    let name = named(cx);
    assert!(name.starts_with("Deny"), "the focus isn't on the waiting card's Deny: {name:?}");
    // A second Return, as a double tap: it may only refuse the next command, never approve it unread.
    press(cx, "enter");
    cx.run_until_parked();
    let allowed = thread.read_with(cx, |t, _| {
        t.items
            .iter()
            .filter(|i| matches!(i, Item::Approval(a) if a.decision.is_some_and(|d| d != skyelab_agent::Decision::Deny)))
            .count()
    });
    assert_eq!(allowed, 1, "a second Return approved the next card");
}

#[cfg(unix)]
#[gpui::test]
fn a_side_chat_answer_lands_on_its_own_composer(cx: &mut TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread_with(&f, true, cx);
    cx.update(|window, _| window.activate_window()); // the keys come from the window in use
    super::side_chat::follow_test::with_side_chat(&ws, &thread, cx);
    let side = ws.read_with(cx, |ws, cx| ws.side_chats[0].read(cx).view.clone());
    wait_until(cx, "the side chat loads", |cx| side.read_with(cx, |v, _| !v.read_only));
    // Its first message carries the parent's context ahead of it, so the ask comes in a follow-up (as in
    // side_chat_allow_test).
    for prompt in ["hello", "permit"] {
        side.update_in(cx, |v, window, cx| v.submit_remote(prompt, window, cx)).expect("sent");
        if prompt == "hello" {
            wait_until(cx, "the first answer", |cx| {
                side.read_with(cx, |v, _| v.last_answer().is_some() && !v.turn_running())
            });
        }
    }
    wait_until(cx, "the side chat's card", |cx| {
        side.read_with(cx, |t, _| t.items.iter().any(|i| matches!(i, Item::Approval(a) if a.decision.is_none())))
    });
    side.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    press_until(cx, "shift-tab", |n| n == "Deny");
    press(cx, "enter");
    cx.run_until_parked();
    assert_eq!(named(cx), "Side chat prompt");
    let in_side = side.update_in(cx, |t, window, cx| t.prompt.read(cx).focus_handle(cx).is_focused(window));
    assert!(in_side, "the focus landed in the main thread's composer, not the side chat's");
}
