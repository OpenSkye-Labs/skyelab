//! #348: a sent message's chips stay with their own send.

use super::thread::composer::composer_queue_test::live::{open, sent, slow_fake};
use super::thread::ThreadView;
use super::thread_model::Item;
use super::threads_test::{fixture, project_thread, setup, wait_until};
use gpui::{Entity, TestAppContext, VisualTestContext};

fn send_key() -> &'static str {
    if cfg!(target_os = "macos") { "cmd-enter" } else { "ctrl-enter" }
}

/// Types `text` with a terminal chip and sends it.
fn send_with_chip(thread: &Entity<ThreadView>, text: &str, cx: &mut VisualTestContext) {
    thread.update_in(cx, |t, window, cx| {
        t.prompt.update(cx, |p, cx| p.set_value(text, window, cx));
        t.focus_prompt(window, cx);
    });
    thread.update(cx, |t, cx| t.add_terminal_context("Terminal 2".into(), "error: boom", cx));
    cx.run_until_parked();
    cx.simulate_keystrokes(send_key());
    cx.run_until_parked();
}

/// The same chip prompt queued twice while a turn runs: each send's bubble keeps its own chip.
#[gpui::test]
fn two_queued_identical_chip_prompts_each_keep_their_chips(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let bin = slow_fake(f.project_dir.parent().expect("root"));
    let (ws, cx) = open(&f, bin, cx);
    let thread = project_thread(&f, &ws, cx);
    thread.update_in(cx, |t, window, cx| {
        t.prompt.update(cx, |p, cx| p.set_value("hold one", window, cx));
        t.focus_prompt(window, cx);
    });
    cx.simulate_keystrokes(send_key());
    wait_until(cx, "the first turn to run", |cx| {
        thread.read_with(cx, |t, _| t.turn_running()) && sent(&f).len() == 1
    });
    send_with_chip(&thread, "look at", cx);
    send_with_chip(&thread, "look at", cx);
    thread.read_with(cx, |t, _| assert_eq!(t.composer.queue.iter().count(), 2, "both queued"));
    wait_until(cx, "the queue to drain", |_| sent(&f).len() >= 3);
    cx.run_until_parked();
    let chips: Vec<usize> = thread.read_with(cx, |t, _| {
        (t.items.iter().enumerate())
            .filter(|(_, i)| matches!(i, Item::Prompt(p) | Item::Steer(p) if p.contains("error: boom")))
            .map(|(ix, _)| {
                (t.sent.get(&t.items, ix).and_then(|s| s.meta.as_ref())).map_or(0, |m| m.contexts.len())
            })
            .collect()
    });
    assert_eq!(chips, [1, 1], "LOST: each queued send draws its own chip");
}
