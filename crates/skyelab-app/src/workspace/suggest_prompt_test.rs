//! Acceptance (#329): Settings → Chat → Labs → Suggest next prompt. Off (the default), a Claude launch passes no
//! `--prompt-suggestions` and nothing is suggested. On, the launch passes it, Claude's guess after the turn shows as the
//! empty prompt's placeholder, Tab takes it into the prompt, and Esc drops it.

use super::thread::ThreadView;
use super::thread_extras::prefs;
use super::thread_model::Item;
use super::worktree_thread_test::{fixture, open_thread, wait_until};
use gpui::{Entity, VisualTestContext};

const GUESS: &str = "run the tests next";

fn send_suggest(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("s u g g e s t");
    cx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-enter"
    } else {
        "ctrl-enter"
    });
    cx.run_until_parked();
}

fn turn_done(thread: &Entity<ThreadView>, cx: &mut VisualTestContext) {
    wait_until(cx, "the turn ends", |cx| {
        thread.read_with(cx, |t, _| {
            t.items.iter().any(|i| matches!(i, Item::Done { .. })) && !t.turn_running()
        })
    });
}

fn placeholder(thread: &Entity<ThreadView>, cx: &mut VisualTestContext) -> String {
    cx.run_until_parked();
    thread.read_with(cx, |t, cx| t.prompt.read(cx).placeholder_text().to_string())
}

fn prompt(thread: &Entity<ThreadView>, cx: &mut VisualTestContext) -> String {
    thread.read_with(cx, |t, cx| t.prompt.read(cx).value().to_string())
}

#[gpui::test]
fn off_by_default_nothing_is_suggested(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread(&f, cx);
    send_suggest(cx);
    turn_done(&thread, cx);
    assert!(!placeholder(&thread, cx).contains(GUESS), "SUGGESTED_WHILE_OFF");
    assert!(thread.read_with(cx, |t, _| t.composer.extras.suggestion.is_none()));
    // The launch itself asked for none (the shown guess is dropped separately).
    let id = thread.read_with(cx, |t, _| t.thread.as_ref().expect("row").id);
    let events = (f.store.lock().expect("lock")).events_since(id, 0).expect("events");
    let env = (events.iter())
        .find(|e| e.payload_json.contains("fake_env"))
        .expect("the fake's env report");
    assert!(
        env.payload_json.contains("argv") && !env.payload_json.contains("--prompt-suggestions"),
        "SUGGESTIONS_ASKED_WHILE_OFF: {}",
        env.payload_json
    );
}

/// Review on #346: a guess that arrives after a newer message (a queued send went out as the turn ended) is the old
/// turn's, so it is dropped rather than shown once the new turn ends.
#[gpui::test]
fn a_guess_after_a_newer_message_is_dropped(cx: &mut gpui::TestAppContext) {
    use super::thread_model::Record;
    use skyelab_agent::Event;
    let f = fixture();
    let (_ws, thread, cx) = open_thread(&f, cx);
    cx.update(|_, cx| prefs::edit(|t| t.suggest_next_prompt = true, cx))
        .detach();
    wait_until(cx, "the switch on", |cx| {
        cx.update(|_, cx| prefs::get(cx).suggest_next_prompt)
    });
    let result = Record::Agent(Event::Result {
        is_error: false,
        duration_ms: 1,
        total_cost_usd: 0.0,
        result: None,
        prompts: 0,
        usage: None,
        turn_cost_usd: None,
    });
    let held = thread.update(cx, |t, cx| {
        t.push(&result, cx);
        t.push(&Record::Prompt("queued".into()), cx);
        t.on_suggestion("STALE".into(), cx);
        let stale = t.composer.extras.suggestion.clone();
        t.push(&result, cx);
        t.on_suggestion(GUESS.into(), cx);
        (stale, t.composer.extras.suggestion.clone())
    });
    assert_eq!(held, (None, Some(GUESS.into())), "STALE_GUESS_KEPT");
}

#[gpui::test]
fn tab_takes_the_suggestion_and_esc_drops_it(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread(&f, cx);
    cx.update(|_, cx| prefs::edit(|t| t.suggest_next_prompt = true, cx))
        .detach();
    wait_until(cx, "the switch on", |cx| {
        cx.update(|_, cx| prefs::get(cx).suggest_next_prompt)
    });
    send_suggest(cx);
    turn_done(&thread, cx);
    wait_until(cx, "the guess shows", |cx| placeholder(&thread, cx) == GUESS);

    // Tab takes it as the prompt's text.
    thread.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.simulate_keystrokes("tab");
    assert_eq!(prompt(&thread, cx), GUESS, "TAB_DIDNT_ACCEPT");
    assert_ne!(placeholder(&thread, cx), GUESS);

    // Esc drops a fresh guess and leaves the prompt empty; Tab then does nothing of ours.
    thread.update_in(cx, |t, window, cx| {
        t.prompt.update(cx, |p, cx| p.set_value("", window, cx));
        t.composer.extras.suggestion = Some(GUESS.into());
        cx.notify();
    });
    assert_eq!(placeholder(&thread, cx), GUESS);
    cx.simulate_keystrokes("escape");
    assert_ne!(placeholder(&thread, cx), GUESS, "ESC_DIDNT_DISMISS");
    assert!(thread.read_with(cx, |t, _| t.composer.extras.suggestion.is_none()));
    cx.simulate_keystrokes("tab");
    assert_ne!(prompt(&thread, cx), GUESS);
}

/// The stash list owns Esc and Tab while open, suggestion or not; and with Labs off a held guess doesn't show.
#[gpui::test]
fn the_stash_list_keeps_its_keys_and_labs_off_hides_the_guess(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread(&f, cx);
    cx.update(|_, cx| prefs::edit(|t| t.suggest_next_prompt = true, cx))
        .detach();
    wait_until(cx, "the switch on", |cx| {
        cx.update(|_, cx| prefs::get(cx).suggest_next_prompt)
    });
    thread.update_in(cx, |t, window, cx| {
        t.composer.extras.suggestion = Some(GUESS.into());
        t.composer.stash_open = Some(0);
        t.focus_prompt(window, cx);
        cx.notify();
    });
    assert_ne!(placeholder(&thread, cx), GUESS, "GUESS_OVER_THE_LIST");
    cx.simulate_keystrokes("escape");
    let (open, held) = thread.read_with(cx, |t, _| {
        (t.composer.stash_open, t.composer.extras.suggestion.is_some())
    });
    assert_eq!((open, held), (None, true), "ESC_ATE_BY_SUGGESTION");
    assert_eq!(placeholder(&thread, cx), GUESS);
    cx.update(|_, cx| prefs::edit(|t| t.suggest_next_prompt = false, cx))
        .detach();
    wait_until(cx, "the switch off", |cx| {
        cx.update(|_, cx| !prefs::get(cx).suggest_next_prompt)
    });
    thread.update(cx, |_, cx| cx.notify());
    assert_ne!(placeholder(&thread, cx), GUESS, "SHOWN_WITH_LABS_OFF");
}
