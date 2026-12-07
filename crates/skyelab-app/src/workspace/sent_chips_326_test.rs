//! Acceptance (#326): a sent message's bubble draws the chips the composer had: a context chip, a file chip and an
//! image thumbnail. Its stored prompt is what the agent got, with no "Attached:" line; a click on a chip shows its
//! text; the chips come back in the reopened thread. (An older thread's "Attached:" row: `sent_image_bubble_test`.)

use super::claude_folded_turns_test::one_view;
use super::thread::ThreadView;
use super::thread::composer::Submit;
use super::thread_model::Item;
use crate::test_wait::wait_until;
use gpui::{AppContext as _, Modifiers, VisualTestContext};

fn names(cx: &mut VisualTestContext) -> Vec<String> {
    (crate::ui::test_support::tree(cx).iter())
        .filter_map(|s| s.label().map(str::to_owned))
        .collect()
}

#[gpui::test]
fn a_sent_message_draws_its_chips_and_images(cx: &mut gpui::TestAppContext) {
    let bin = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, skyelab_core::Provider::Claude, bin.clone(), None);
    let view = one.view.clone();
    let home = tempfile::tempdir().expect("tempdir");
    let notes = home.path().join("notes.txt");
    std::fs::write(&notes, "remember the milk").expect("notes");
    let shot = home.path().join("shot.png");
    std::fs::write(&shot, crate::ui::image_bombs::real(image::ImageFormat::Png, 8)).expect("png");

    view.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.simulate_input("look at");
    view.update(cx, |t, cx| t.add_terminal_context("Terminal 2".into(), "error: boom", cx));
    cx.run_until_parked();
    view.update_in(cx, |t, window, cx| t.attach_paths(vec![notes, shot], window, cx));
    wait_until(cx, "both files are attached", |cx| {
        view.read_with(cx, |t, _| t.composer.attachments.len() == 2)
    });
    view.update_in(cx, |t, window, cx| t.submit(Submit::Send, window, cx));
    wait_until(cx, "the prompt row", |cx| {
        view.read_with(cx, |t, _| t.items.iter().any(|i| matches!(i, Item::Prompt(_))))
    });
    cx.run_until_parked();

    let sent = view.read_with(cx, |t, _| {
        (t.items.iter())
            .find_map(|i| match i {
                Item::Prompt(p) => Some(p.clone()),
                _ => None,
            })
            .expect("a prompt")
    });
    assert!(!sent.contains("Attached:"), "NO_LINE: {sent:?}");
    assert!(
        sent.contains("Terminal 2 output") && sent.contains("error: boom"),
        "the agent's text is unchanged: {sent:?}"
    );

    let shown = names(cx);
    for want in [
        "Terminal chip: Terminal 2 · 1 line",
        "File chip: notes.txt",
        "Open image shot.png",
    ] {
        assert!(shown.iter().any(|n| n == want), "NO_CHIP: no {want:?} in {shown:?}");
    }
    let text: Vec<String> = super::shown_text::shown("prompt-text").into_iter().map(|(t, _)| t).collect();
    assert!(
        text.iter().any(|t| t.contains("look at")) && !text.iter().any(|t| t.contains("error: boom")),
        "the bubble shows the typed text, its context folded into the chip: {text:?}"
    );

    // A click on the file chip shows its text; one on the terminal chip swaps in that chip's text.
    let chip = |i: usize, cx: &mut VisualTestContext| {
        let tree = crate::ui::test_support::tree(cx);
        let want = ["Terminal chip: Terminal 2 · 1 line", "File chip: notes.txt"][i];
        (tree.iter().find(|s| s.label() == Some(want)))
            .unwrap_or_else(|| panic!("no {want}"))
            .bounds()
    };
    let at = chip(1, cx).center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    let open = super::shown_text::shown("sent-chip-text");
    assert!(open.iter().any(|(t, _)| t.contains("remember the milk")), "PREVIEW: {open:?}");
    let at = chip(0, cx).center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    let open: Vec<String> = super::shown_text::shown("sent-chip-text").into_iter().map(|(t, _)| t).collect();
    assert!(open.iter().any(|t| t.contains("error: boom")), "SWAP: {open:?}");

    // Reopened from the store, the bubble has its chips again.
    wait_until(cx, "the turn ended", |cx| view.read_with(cx, |t, _| t.thread.is_some() && !t.working()));
    let (thread, config) = view.read_with(cx, |t, _| (t.thread.clone().expect("row"), t.config.clone()));
    let store = one.store.clone();
    let id = thread.id;
    wait_until(cx, "the chips are stored", |cx| {
        let _ = cx;
        !store.lock().expect("lock").sent_messages(id).expect("read").is_empty()
    });
    let backend = super::Backend { store, claude_bin: bin };
    let reopened = cx.update(|window, cx| cx.new(|cx| ThreadView::open(thread, config, backend, window, cx)));
    wait_until(cx, "the reopened chips", |cx| {
        reopened.read_with(cx, |v: &ThreadView, _| {
            let ix = v.items.iter().position(|i| matches!(i, Item::Prompt(_)));
            ix.and_then(|ix| v.sent.get(&v.items, ix)).is_some_and(|s| {
                let meta = s.meta.as_ref();
                meta.is_some_and(|m| m.contexts.len() == 1 && m.files == ["notes.txt", "shot.png"])
                    && s.images.len() == 1
                    && s.texts.len() == 1
            })
        })
    });
}
