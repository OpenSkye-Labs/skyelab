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

/// A long terminal context: its chip's preview is cut, and Copy gives the whole text.
#[gpui::test]
fn a_long_context_chip_copies_its_full_text(cx: &mut TestAppContext) {
    use super::thread::composer::Submit;
    let bin = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = super::claude_folded_turns_test::one_view(cx, skyelab_core::Provider::Claude, bin, None);
    let view = one.view.clone();
    let long: String = (0..2000).map(|i| format!("line {i:05}\n")).collect();
    view.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.simulate_input("look at");
    view.update(cx, |t, cx| t.add_terminal_context("Terminal 2".into(), &long, cx));
    cx.run_until_parked();
    let kept = view.read_with(cx, |t, _| t.composer.contexts[0].text.clone());
    assert!(kept.chars().count() > 4000, "a context longer than the preview: {}", kept.len());
    view.update_in(cx, |t, window, cx| t.submit(Submit::Send, window, cx));
    wait_until(cx, "the prompt row", |cx| {
        view.read_with(cx, |t, _| t.items.iter().any(|i| matches!(i, Item::Prompt(_))))
    });
    cx.run_until_parked();
    let find = |want: &str, cx: &mut VisualTestContext| {
        let tree = crate::ui::test_support::tree(cx);
        (tree.iter().find(|s| s.label().is_some_and(|l| l.starts_with(want))))
            .unwrap_or_else(|| panic!("no {want}"))
            .bounds()
            .center()
    };
    let chip = find("Terminal chip: Terminal 2", cx);
    cx.simulate_click(chip, gpui::Modifiers::none());
    cx.run_until_parked();
    let copy = find("Copy full text: Terminal 2", cx);
    cx.simulate_click(copy, gpui::Modifiers::none());
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|c| c.text()));
    assert_eq!(copied.as_deref(), Some(kept.as_str()), "CUT: Copy gives the whole context");
}

/// A queued send removed unsent lets go of its chips: sixteen of them never push out one still queued.
#[test]
fn a_removed_queued_send_never_pushes_out_a_queued_ones_chips() {
    use super::thread::composer::composer_context::ChipKind;
    use super::thread::composer::composer_inline::marker_of;
    let mut sent = super::sent_message::SentMessages::default();
    let note = |sent: &mut super::sent_message::SentMessages, text: &str| {
        let context = super::sent_message::SentContext {
            kind: ChipKind::Terminal,
            label: "Terminal 2".into(),
            text: "error: boom".into(),
            thread: None,
            comment: String::new(),
        };
        sent.note(text, &format!("look {}", marker_of("Terminal 2", 1)), vec![context]);
    };
    note(&mut sent, "kept");
    sent.hold("kept", 1);
    for id in 2..40 {
        note(&mut sent, "removed");
        sent.hold("removed", id);
        sent.drop_held(id);
    }
    sent.release(1);
    let items = [Item::Prompt("kept".into())];
    assert!(sent.keep(&items, "kept", &[]).message.is_some(), "EVICTED: the queued send keeps its chips");
}
