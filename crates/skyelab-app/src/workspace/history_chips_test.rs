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
