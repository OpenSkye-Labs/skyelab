//! A message the agent refused goes back into the prompt once it is empty, from the prompt's own change event, not
//! from the thread's render. Terminal excerpt chips keep their ids when an earlier one goes.

use super::threads_test::{fixture, open_workspace, project_thread, setup};
use gpui::TestAppContext;

#[gpui::test]
fn a_refused_message_waits_for_an_empty_prompt(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    thread.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.simulate_keystrokes("n e w");
    thread.update(cx, |t, cx| {
        t.composer.restore = Some(("refused".into(), Vec::new()));
        cx.notify();
    });
    cx.run_until_parked();
    let prompt = |cx: &mut gpui::VisualTestContext| {
        thread.read_with(cx, |t, cx| t.prompt.read(cx).value().to_string())
    };
    assert_eq!(prompt(cx), "new", "a redraw keeps what the user typed");
    cx.simulate_keystrokes("backspace backspace backspace");
    cx.run_until_parked();
    assert_eq!(
        prompt(cx),
        "refused",
        "RESTORE_MISSED once the prompt emptied"
    );
    assert!(thread.read_with(cx, |t, _| t.composer.restore.is_none()));
}

#[gpui::test]
fn excerpt_chips_keep_their_ids_when_an_earlier_one_goes(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    thread.update(cx, |t, cx| {
        for n in 0..9 {
            t.add_terminal_context(format!("Terminal {n}").into(), "output", cx);
        }
    });
    let chips: Vec<(u64, String)> = thread.read_with(cx, |t, _| {
        let contexts = &t.composer.contexts;
        contexts
            .iter()
            .map(|c| (c.id, c.label.to_string()))
            .collect()
    });
    // The ninth pushed the first out; the rest keep the ids their markers use.
    let first = chips[0].0;
    let expected: Vec<(u64, String)> = (1..9)
        .map(|n| (first + n - 1, format!("Terminal {n}")))
        .collect();
    assert_eq!(chips, expected, "CHIP_IDS_SHIFTED");
}

#[gpui::test]
fn a_refused_message_comes_back_when_a_send_empties_the_prompt(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    thread.update_in(cx, |t, window, cx| {
        t.prompt
            .update(cx, |p, cx| p.set_value("typed", window, cx));
        t.composer.restore = Some(("refused".into(), Vec::new()));
        // What a send does: it clears the prompt with set_value, which emits no Change.
        t.queue_prompt("typed".into(), window, cx);
    });
    cx.run_until_parked();
    let shown = thread.read_with(cx, |t, cx| t.prompt.read(cx).value().to_string());
    assert_eq!(
        shown, "refused",
        "RESTORE_MISSED after a programmatic clear"
    );
}
