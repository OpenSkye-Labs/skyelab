//! #210: answering a permission card from the keyboard leaves the focus on the composer (T3's `focusComposer` after
//! an approval), or on the next waiting card's first button, never on nothing.

use super::focus_rig::{named, press, press_until};
use super::thread_model::Item;
use super::worktree_thread_test::{Fixture, fixture, open_thread_with, wait_until};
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

fn waiting(thread: &gpui::Entity<super::ThreadView>, cx: &mut gpui::VisualTestContext) -> usize {
    thread.read_with(cx, |t, _| {
        t.items.iter().filter(|i| matches!(i, Item::Approval(a) if a.decision.is_none())).count()
    })
}

/// Answers the first of two Bash asks with Allow once from the keyboard (#219's steps), once `asked` cards wait;
/// `prompt` picks the order the fake asks in.
fn answer_first_of_two<'a>(
    f: &Fixture,
    prompt: &'static str,
    asked: usize,
    cx: &'a mut TestAppContext,
) -> (
    gpui::Entity<super::Workspace>, // held: the window's workspace lives as long as the test
    gpui::Entity<super::ThreadView>,
    &'a mut gpui::VisualTestContext,
) {
    let (ws, thread, cx) = open_thread_with(f, true, cx);
    cx.update(|window, _| window.activate_window()); // the keys come from the window in use
    thread.update(cx, |t, _| t.mode = skyelab_agent::Mode::Default);
    super::threads_test::resume::send_text(&thread, prompt, cx);
    wait_until(cx, "the cards", |cx| waiting(&thread, cx) == asked);
    thread.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    press_until(cx, "shift-tab", |n| n == "Allow once");
    press(cx, "enter");
    (ws, thread, cx)
}

/// A second Return, as a double tap: it may only refuse the next command, never approve it unread.
fn double_tap_only_denies(thread: &gpui::Entity<super::ThreadView>, cx: &mut gpui::VisualTestContext) {
    press(cx, "enter");
    wait_until(cx, "the second answer", |cx| waiting(thread, cx) == 0);
    let decisions: Vec<_> = thread.read_with(cx, |t, _| {
        t.items.iter().filter_map(|i| match i {
            Item::Approval(a) => a.decision,
            _ => None,
        }).collect()
    });
    // Items keep the order the cards came in, not the order they were answered (the dock shows the newest first).
    let denied = decisions.iter().filter(|d| **d == skyelab_agent::Decision::Deny).count();
    assert_eq!((decisions.len(), denied), (2, 1), "one Allow once, then a Return that only denies: {decisions:?}");
}

/// #219: Claude Code asks one call at a time, so the second card arrives after the first answer's focus landed on the
/// prompt. The focus moves on to its Deny.
#[cfg(unix)] // the fake agent is a shell script
#[gpui::test]
fn the_next_card_asked_after_the_answer_takes_the_focus_to_its_deny(cx: &mut TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = answer_first_of_two(&f, "permit two", 1, cx);
    wait_until(cx, "the second card", |cx| waiting(&thread, cx) == 1);
    cx.run_until_parked();
    let name = named(cx);
    assert!(name.starts_with("Deny"), "the focus isn't on the next card's Deny: {name:?}");
    double_tap_only_denies(&thread, cx);
}

/// #219: typing before the next card arrives keeps the focus in the prompt; the card is reached with Tab.
#[cfg(unix)]
#[gpui::test]
fn typing_before_the_next_card_keeps_the_focus_in_the_prompt(cx: &mut TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = answer_first_of_two(&f, "permit two", 1, cx);
    assert_eq!(named(cx), "Message prompt");
    cx.simulate_input("x");
    wait_until(cx, "the second card", |cx| waiting(&thread, cx) == 1);
    cx.run_until_parked();
    assert_eq!(named(cx), "Message prompt", "a card took the focus from a prompt being typed in");
    assert_eq!(thread.read_with(cx, |t, cx| t.prompt.read(cx).value()), "x");
}

/// Both asks waiting before the answer (an order Claude Code doesn't send, kept as the other case of #210).
#[cfg(unix)]
#[gpui::test]
fn with_a_second_card_waiting_the_focus_goes_to_it(cx: &mut TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = answer_first_of_two(&f, "permit two upfront", 2, cx);
    let name = named(cx);
    assert!(name.starts_with("Deny"), "the focus isn't on the waiting card's Deny: {name:?}");
    double_tap_only_denies(&thread, cx);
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
