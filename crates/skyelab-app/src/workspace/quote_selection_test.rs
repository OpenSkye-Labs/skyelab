//! Acceptance: dragging over an agent reply's text offers a floating "Quote" button; it adds the selection as a Quote
//! chip, sent as a markdown quote before the typed text. A plain click offers nothing.

use super::composer_context::ChipKind;
use super::threads_test::{
    fixture, open_workspace, project_thread, setup, type_and_send, wait_done,
};
use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px};

fn quote_shown(cx: &mut VisualTestContext) -> bool {
    cx.debug_bounds("quote-selection").is_some()
}

#[gpui::test]
fn drag_select_quote_send(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    type_and_send(&thread, cx);
    wait_done(&thread, cx);
    cx.run_until_parked();
    let reply = cx.debug_bounds("reply-text").expect("a reply drawn");
    let y = reply.top() + px(8.);

    // A press and release on the text without moving selects nothing.
    let at = point(reply.left() + px(4.), y);
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert!(!quote_shown(cx), "QUOTE_WITHOUT_SELECTION");

    // A drag across the first line selects it.
    let to = point(reply.left() + px(200.), y);
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert!(quote_shown(cx), "NO_QUOTE_BUTTON");

    let button = cx.debug_bounds("quote-selection").expect("quote button");
    cx.simulate_click(button.center(), Modifiers::none());
    cx.run_until_parked();
    let chip = thread
        .read_with(cx, |t, _| t.composer.contexts.first().cloned())
        .expect("QUOTE_NOT_ADDED");
    assert_eq!(chip.kind, ChipKind::Quote);
    assert!(!chip.text.trim().is_empty());
    assert!(
        "## Summary\n\nThe workspace has four crates".contains(chip.text.trim())
            || chip.text.contains("Summary"),
        "the selection is the reply's text: {:?}",
        chip.text
    );
    assert!(!quote_shown(cx), "the button goes once used");

    // The chip went in at the caret; a question typed after it.
    let sent = thread.read_with(cx, |t, cx| {
        t.with_contexts(&format!("{} why?", t.prompt.read(cx).value().trim()), false)
    });
    assert!(sent.starts_with("> "), "QUOTE_NOT_MARKDOWN: {sent}");
    assert!(sent.ends_with(" why?"), "the quote goes first: {sent}");
    assert!(
        !sent.contains("skyelab-context"),
        "the chip reads as its label: {sent}"
    );
    assert!(!sent.contains("```"), "a quote is not fenced: {sent}");
}

#[test]
fn quoted_prefixes_every_line() {
    assert_eq!(
        skyelab_core::terminal_context::quoted("a\n\nb\n"),
        "> a\n>\n> b"
    );
}

/// #327: an open quote chip takes a comment, sent right after the quote; "Go to source" finds the quoted words in
/// the thread; the prompt stash keeps the comment.
#[gpui::test]
fn cite_comment_go_to_source_and_stash(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    type_and_send(&thread, cx);
    wait_done(&thread, cx);
    thread.update_in(cx, |t, window, cx| {
        t.prompt.update(cx, |p, cx| p.set_value("", window, cx));
        t.quote_text("The workspace has four crates", None, window, cx);
    });
    let chip = thread.read_with(cx, |t, _| t.composer.contexts[0].clone());
    let marker = super::composer_inline::context_marker(&chip);
    thread.update_in(cx, |t, window, cx| t.open_chip(&marker, window, cx));
    cx.run_until_parked();
    let named = |label: &str, cx: &mut VisualTestContext| {
        cx.update(|window, _| {
            crate::ui::test_support::snapshots(window)
                .iter()
                .any(|s| s.label() == Some(label))
        })
    };
    assert!(named("Comment on the quote", cx), "NO_COMMENT_FIELD");
    assert!(named("Go to source", cx), "NO_GO_TO_SOURCE");
    // The field has focus: typing lands in the comment, Enter goes back to the prompt.
    cx.simulate_keystrokes("w h y enter");
    let comment = thread.read_with(cx, |t, _| t.composer.contexts[0].comment.clone());
    assert_eq!(comment, "why");
    let sent = thread.read_with(cx, |t, cx| {
        t.with_contexts(&t.prompt.read(cx).value(), false)
    });
    assert!(
        sent.starts_with("> The workspace has four crates\n\nwhy"),
        "COMMENT_NOT_AFTER_QUOTE: {sent:?}"
    );

    thread.update_in(cx, |t, window, cx| {
        t.go_to_quote_source(chip.id, window, cx)
    });
    let (query, found) = thread.read_with(cx, |t, cx| {
        let find = &t.timeline.find;
        let query = find.input.as_ref().map(|i| i.read(cx).value().to_string());
        (query, find.matches.len())
    });
    assert_eq!(query.as_deref(), Some("The workspace has four crates"));
    assert!(found >= 1, "the quoted words are found in the reply");

    // Stash and restore: the comment comes back with its chip.
    thread.update_in(cx, |t, window, cx| {
        t.stash_prompt(&super::composer_stash::StashPrompt, window, cx)
    });
    let owner = || {
        let s = f.store.lock().expect("store");
        s.drafts_with_prefix("stash:")
            .expect("list")
            .first()
            .map(|d| d.owner.clone())
    };
    super::threads_test::wait_until(cx, "stashed", |_| owner().is_some());
    let owner = owner().expect("stashed");
    thread.update_in(cx, |t, window, cx| t.restore_stash(owner, window, cx));
    super::threads_test::wait_until(cx, "restored", |cx| {
        thread.read_with(cx, |t, _| t.composer.contexts.len() == 1)
    });
    let back = thread.read_with(cx, |t, _| t.composer.contexts[0].comment.clone());
    assert_eq!(back, "why", "STASH_LOST_COMMENT");
}
