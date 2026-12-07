//! #325: context and file chips sit inline in the prompt at the caret. Each one inserts there, deletes whole (the last
//! chip of a file takes the file with it), opens its source when clicked, survives copy/paste inside the composer and
//! the prompt stash, and reads as its label in what the agent gets, its hidden characters named.

use super::composer_context::ChipKind;
use super::composer_review_test::view_with;
use super::thread::{ThreadView, ThreadViewEvent};
use gpui::{ClipboardItem, Entity, Modifiers, VisualTestContext};

const CMD: &str = if cfg!(target_os = "macos") {
    "cmd"
} else {
    "ctrl"
};

/// The prompt's text and each token's (text, label).
fn prompt(
    view: &Entity<ThreadView>,
    cx: &mut VisualTestContext,
) -> (String, Vec<(String, String)>) {
    view.read_with(cx, |t, cx| {
        let p = t.prompt.read(cx);
        let tokens = p.tokens().iter();
        let tokens = tokens.map(|s| (s.token().text().to_string(), s.token().label().to_string()));
        (p.value().to_string(), tokens.collect())
    })
}

fn files(view: &Entity<ThreadView>, cx: &mut VisualTestContext) -> Vec<String> {
    view.read_with(cx, |t, _| {
        t.composer
            .attachments
            .iter()
            .map(|a| a.name.clone())
            .collect()
    })
}

fn type_text(view: &Entity<ThreadView>, text: &str, cx: &mut VisualTestContext) {
    view.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.simulate_input(text);
    cx.run_until_parked();
}

#[gpui::test]
fn a_chip_goes_in_at_the_caret_and_deletes_whole(cx: &mut gpui::TestAppContext) {
    let (_home, _dir, _config, view, cx) = view_with(cx, None);
    type_text(&view, "look at", cx);
    view.update(cx, |t, cx| {
        t.add_terminal_context("Terminal 2".into(), "error: boom", cx)
    });
    cx.run_until_parked();
    let marker = view.read_with(cx, |t, _| {
        super::composer_inline::context_marker(&t.composer.contexts[0])
    });
    let (text, tokens) = prompt(&view, cx);
    assert_eq!(
        text,
        format!("look at {marker} "),
        "INSERT: at the caret, a space before and after"
    );
    assert_eq!(
        tokens,
        [(marker.clone(), "Terminal 2 · 1 line".into())],
        "drawn as a chip"
    );

    type_text(&view, "now", cx);
    let sent = view.read_with(cx, |t, cx| t.sent_now(cx));
    assert_eq!(
        sent,
        "look at Terminal 2 now\n\nTerminal 2 output:\n```text\nerror: boom\n```"
    );

    // Backspace over "now" and the space, then once more: the chip goes whole and is no longer sent.
    cx.simulate_keystrokes("backspace backspace backspace backspace backspace");
    cx.run_until_parked();
    assert_eq!(
        prompt(&view, cx),
        ("look at ".into(), vec![]),
        "DELETE: one backspace takes the chip"
    );
    assert_eq!(
        view.read_with(cx, |t, cx| t.sent_now(cx)),
        "look at",
        "a deleted chip isn't sent"
    );
    // Undo brings the chip back, still live.
    cx.simulate_keystrokes(&format!("{CMD}-z"));
    cx.run_until_parked();
    assert_eq!(prompt(&view, cx).1.len(), 1, "UNDO: the chip is back");
    assert!(
        view.read_with(cx, |t, cx| t.sent_now(cx))
            .contains("error: boom")
    );
}

#[gpui::test]
fn deleting_a_files_last_chip_removes_the_file(cx: &mut gpui::TestAppContext) {
    let (_home, _dir, _config, view, cx) = view_with(cx, None);
    view.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    let long = "line\n".repeat(skyelab_core::prompt::LONG_PASTE_BYTES.div_ceil(5));
    view.update_in(cx, |t, window, cx| {
        t.attach_clipboard(&ClipboardItem::new_string(long.clone()), window, cx)
    });
    cx.run_until_parked();
    let chip = "[pasted-text.txt](skyelab-file:pasted-text.txt)";
    assert_eq!(
        prompt(&view, cx),
        (
            format!("{chip} "),
            vec![(chip.into(), "pasted-text.txt".into())]
        )
    );
    assert_eq!(files(&view, cx), ["pasted-text.txt"]);

    // Copy the chip and paste it back: two chips of one file.
    view.update(cx, |t, cx| {
        t.prompt
            .update(cx, |p, cx| p.set_selected_range(0..chip.len(), cx))
    });
    cx.simulate_keystrokes(&format!("{CMD}-c"));
    view.update(cx, |t, cx| {
        let end = t.prompt.read(cx).value().len();
        t.prompt
            .update(cx, |p, cx| p.set_selected_range(end..end, cx))
    });
    cx.simulate_keystrokes(&format!("{CMD}-v"));
    cx.run_until_parked();
    let (text, tokens) = prompt(&view, cx);
    assert_eq!(
        text,
        format!("{chip} {chip}"),
        "PASTE: the copy is the chip's marker"
    );
    assert_eq!(tokens.len(), 2, "PASTE: both are chips");
    assert_eq!(files(&view, cx), ["pasted-text.txt"], "still one file");

    // Deleting one chip keeps the file; deleting its last one removes it.
    cx.simulate_keystrokes("backspace");
    cx.run_until_parked();
    assert_eq!(
        files(&view, cx),
        ["pasted-text.txt"],
        "another chip of it is left"
    );
    cx.simulate_keystrokes("backspace backspace");
    cx.run_until_parked();
    assert_eq!(prompt(&view, cx).0, "");
    assert!(
        files(&view, cx).is_empty(),
        "LAST_CHIP: the file goes with its last chip"
    );
}

#[gpui::test]
fn clicking_a_chip_opens_its_source(cx: &mut gpui::TestAppContext) {
    let (_home, _dir, _config, view, cx) = view_with(cx, None);
    let events = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = events.clone();
    cx.update(|_, cx| {
        cx.subscribe(&view, move |_, e: &ThreadViewEvent, _| {
            seen.borrow_mut()
                .push(matches!(e, ThreadViewEvent::OpenChanges))
        })
        .detach()
    });
    view.update(cx, |t, cx| {
        t.add_terminal_context("Terminal 1".into(), "$ make", cx)
    });
    cx.run_until_parked();
    let chip = cx
        .debug_bounds("inline-chip")
        .expect("the chip is drawn in the prompt");
    cx.simulate_click(chip.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(
        view.read_with(cx, |t, _| t.composer.contexts[0].open),
        "CLICK: a terminal chip shows its text"
    );
    assert!(
        cx.debug_bounds("composer-chip-text").is_some(),
        "its text shows above the prompt"
    );

    // A review chip opens the Changes tab.
    view.update(cx, |t, cx| {
        t.push_context(
            ChipKind::Review,
            "1 comment".into(),
            "why?".into(),
            None,
            cx,
        )
    });
    cx.run_until_parked();
    let marker = view.read_with(cx, |t, _| {
        super::composer_inline::context_marker(&t.composer.contexts[1])
    });
    view.update_in(cx, |t, window, cx| t.open_chip(&marker, window, cx));
    assert_eq!(
        *events.borrow(),
        [true],
        "CLICK: a review chip opens the Changes tab"
    );
}

#[gpui::test]
fn a_chips_hidden_characters_are_named_where_shown_and_sent(cx: &mut gpui::TestAppContext) {
    let (_home, _dir, _config, view, cx) = view_with(cx, None);
    view.update(cx, |t, cx| {
        t.add_terminal_context("Term\u{200B}inal".into(), "ok", cx)
    });
    cx.run_until_parked();
    let (text, tokens) = prompt(&view, cx);
    assert!(!text.contains('\u{200B}'), "HIDDEN_IN_MARKER: {text:?}");
    assert_eq!(tokens[0].1, "Term⟪ZWSP⟫inal · 1 line", "the chip names it");
    let sent = view.read_with(cx, |t, cx| t.sent_now(cx));
    assert!(
        sent.starts_with("Term⟪ZWSP⟫inal\n\n"),
        "the agent reads it named: {sent:?}"
    );
}

#[gpui::test]
fn a_dropped_file_joins_a_prompt_that_holds_a_context_chip(cx: &mut gpui::TestAppContext) {
    let (_home, dir, _config, view, cx) = view_with(cx, None);
    type_text(&view, "compare", cx);
    view.update(cx, |t, cx| {
        t.add_terminal_context("Terminal 1".into(), "ok", cx)
    });
    cx.run_until_parked();
    type_text(&view, "with ", cx);
    let file = dir.join("todo.md");
    std::fs::write(&file, "other notes").expect("file");
    view.update_in(cx, |t, window, cx| {
        t.attach_paths(vec![file.clone()], window, cx)
    });
    cx.run_until_parked();
    assert_eq!(files(&view, cx), ["todo.md"]);
    let (text, tokens) = prompt(&view, cx);
    assert!(
        text.ends_with("with [todo.md](skyelab-file:todo.md) "),
        "{text:?}"
    );
    assert_eq!(tokens.len(), 2);
}

#[gpui::test]
fn a_prompt_cleared_by_the_program_keeps_its_files(cx: &mut gpui::TestAppContext) {
    let (_home, dir, _config, view, cx) = view_with(cx, None);
    let file = dir.join("todo.md");
    std::fs::write(&file, "other notes").expect("file");
    view.update_in(cx, |t, window, cx| {
        t.attach_paths(vec![file.clone()], window, cx)
    });
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |t, cx| t.plain_prompt(cx)),
        "todo.md ",
        "an answer reads the chip's name"
    );
    // `/side` and a docked question's next step clear the prompt without a Change, then restore the draft.
    view.update_in(cx, |t, window, cx| {
        t.prompt.update(cx, |p, cx| p.set_value("", window, cx));
        t.restore_draft(window, cx);
    });
    type_text(&view, "x", cx);
    assert_eq!(
        files(&view, cx),
        ["todo.md"],
        "STALE_CHIP_FILES: a cleared chip isn't a deleted one"
    );
}
