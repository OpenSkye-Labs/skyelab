//! Acceptance (#329): ArrowUp recall brings back a sent prompt's context chips as chips, with the text that was typed,
//! and moving on to another entry takes them away again.

use super::thread::composer::composer_context::ChipKind;
use super::threads_test::resume::send_text;
use super::worktree_thread_test::{fixture, open_thread, wait_until};

#[gpui::test]
fn recall_brings_back_the_prompts_chips(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (_ws, view, cx) = open_thread(&f, cx);
    view.update(cx, |t, cx| t.add_terminal_context("Terminal 1".into(), "$ make", cx));
    send_text(&view, "why did it fail", cx);
    wait_until(cx, "the turn ends", |cx| {
        view.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running() && !t.starting)
    });
    send_text(&view, "turn two", cx);
    wait_until(cx, "the second turn ends", |cx| {
        view.read_with(cx, |t, _| !t.turn_running() && !t.starting)
    });
    let state = |cx: &mut gpui::VisualTestContext| {
        view.read_with(cx, |t, cx| {
            let chips: Vec<(ChipKind, String)> =
                (t.composer.contexts.iter()).map(|c| (c.kind, c.text.clone())).collect();
            (t.prompt.read(cx).value().to_string(), chips)
        })
    };
    assert_eq!(state(cx), (String::new(), vec![]), "sending took the chip");
    view.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));

    cx.simulate_keystrokes("up");
    assert_eq!(state(cx), ("turn two".into(), vec![]));
    cx.simulate_keystrokes("up");
    assert_eq!(
        state(cx),
        (
            "why did it fail".into(),
            vec![(ChipKind::Terminal, "$ make".into())]
        ),
        "CHIPS_NOT_RECALLED"
    );
    cx.simulate_keystrokes("down");
    assert_eq!(state(cx), ("turn two".into(), vec![]), "RECALLED_CHIP_STAYED");
}

/// Review on #346: a typed `\n\nAttached: ` doesn't lose the chips (history and the chip store key alike), a thread
/// chip keeps its hover card's thread, a refused send keeps them marked as recalled (moving on still takes them), and
/// chips that no longer fit say so.
#[gpui::test]
fn recall_keeps_its_chips_through_odd_text_refusal_and_a_full_composer(cx: &mut gpui::TestAppContext) {
    use super::thread_model::Record;
    let (r, cx) = super::manage_harness::rig(cx);
    let id = r.thread("chips", cx);
    // Resumable, with no agent running: a send resumes it, and that is where it is refused.
    (r.f.store.lock().expect("lock"))
        .set_agent_session_id(id, Some("s1"))
        .expect("session");
    let view = r.open(id, cx);
    cx.run_until_parked();
    // The chip sits inline (#325): its marker is part of what was typed.
    view.update(cx, |t, cx| {
        assert!(t.push_context(ChipKind::Thread, "T".into(), "THREAD_CTX".into(), None, cx));
        t.composer.contexts.last_mut().expect("chip").thread = Some(7);
    });
    cx.run_until_parked(); // the marker goes in after the update
    let typed = view.update_in(cx, |t, window, cx| {
        let typed = format!("see {}\n\nAttached: x", t.prompt.read(cx).value().trim());
        let full = t.take_contexts(typed.clone(), false);
        t.push(&Record::Prompt(full), cx);
        t.prompt.update(cx, |p, cx| p.set_value("", window, cx));
        typed
    });
    let state = |cx: &mut gpui::VisualTestContext| {
        view.read_with(cx, |t, cx| {
            let chips: Vec<(String, Option<i64>)> =
                (t.composer.contexts.iter()).map(|c| (c.text.clone(), c.thread)).collect();
            let prompt = t.prompt.read(cx).value().to_string();
            // The recalled chip has a new id: compare the text as it reads, and check its marker names the live chip.
            let markers = super::thread::composer::composer_inline::find_markers(&prompt);
            let live = markers.iter().all(|m| t.composer.contexts.iter().any(|c| c.id.to_string() == m.id));
            assert!(live, "STALE_MARKER: {prompt:?} names a chip the composer doesn't hold");
            (super::thread::composer::composer_inline::unmarked(&prompt, true), chips)
        })
    };
    view.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.simulate_keystrokes("up");
    let shown = super::thread::composer::composer_inline::unmarked(&typed, true);
    let recalled = (shown, vec![("THREAD_CTX".to_owned(), Some(7))]);
    assert_eq!(state(cx), recalled, "CHIPS_OR_THREAD_LOST");

    // No account may run here now: the send is refused and everything stays.
    view.update(cx, |t, _| t.config = Default::default());
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(state(cx), recalled, "refused: the prompt and its chips stay");
    cx.simulate_keystrokes("down down down");
    let empty = (String::new(), vec![]);
    assert_eq!(state(cx), empty, "REFUSED_SEND_KEPT_RECALLED_CHIPS");

    view.update(cx, |t, cx| {
        for i in 0..super::thread::composer::composer_context::MAX_CONTEXTS {
            t.push_context(ChipKind::Quote, "q".into(), format!("Q{i}"), None, cx);
        }
    });
    cx.run_until_parked();
    // Recall needs an empty prompt; the eight chips stay held (dormant, for undo) with their markers cleared.
    view.update_in(cx, |t, window, cx| {
        t.prompt.update(cx, |p, cx| p.set_value("", window, cx))
    });
    cx.simulate_keystrokes("up");
    let notice = view.read_with(cx, |t, _| t.composer.notice.clone());
    assert!(
        notice.is_some_and(|n| n.contains("didn't come back")),
        "FULL_COMPOSER_DROPPED_CHIPS_SILENTLY"
    );
}
