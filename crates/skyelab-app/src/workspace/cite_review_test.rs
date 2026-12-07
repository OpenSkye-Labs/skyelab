//! #349's review of Cite: a whole reply's "Go to source" finds the reply as drawn, a repeat scrolls back to the
//! first match, each quote's comment field sits under its own quote, and the sent bubble keeps the comment.

use super::composer_inline::context_marker;
use super::threads_test::{
    fixture, open_workspace, project_thread, setup, type_and_send, wait_done,
};
use crate::ui::test_support::snapshots;
use crate::workspace::thread_find::FindHost as _;
use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext};

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        window.draw(cx).clear(cx);
    });
}

#[gpui::test]
fn whole_reply_go_to_source_finds_the_drawn_text_every_time(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    // The prompt holds the word too: two rows match, the prompt first.
    thread.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.simulate_keystrokes("S u m m a r y ? enter");
    wait_done(&thread, cx);
    draw(cx);
    // The reply's right-click "Quote into composer": its markdown, `## Summary` first.
    let at = cx.debug_bounds("reply-text").expect("a reply").center();
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
    draw(cx);
    cx.simulate_keystrokes("down down down enter");
    draw(cx);
    let chip = thread
        .read_with(cx, |t, _| t.composer.contexts.first().cloned())
        .expect("quote chip");
    assert!(chip.text.starts_with("## Summary"), "{:?}", chip.text);

    let go = |cx: &mut VisualTestContext| {
        thread.update_in(cx, |t, window, cx| t.go_to_quote_source(chip.id, window, cx));
        thread.read_with(cx, |t, cx| {
            let find = &t.timeline.find;
            let query = find.input.as_ref().map(|i| i.read(cx).value().to_string());
            (query, find.matches.len(), find.active)
        })
    };
    let (query, found, active) = go(cx);
    assert_eq!(query.as_deref(), Some("Summary"), "MARKDOWN_NEEDLE");
    assert!(found >= 2, "both replies match: {found}");
    assert_eq!(active, 0);
    // Stepped on, then Go to source again: back on the quote's first match.
    thread.update(cx, |t, cx| t.find_step(true, cx));
    assert_eq!(thread.read_with(cx, |t, _| t.timeline.find.active), 1);
    let (_, _, active) = go(cx);
    assert_eq!(active, 0, "REPEAT_DOES_NOT_REVEAL");
}

#[gpui::test]
fn each_quote_keeps_its_comment_field_and_the_bubble_its_comment(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    type_and_send(&thread, cx);
    wait_done(&thread, cx);
    thread.update_in(cx, |t, window, cx| {
        t.prompt.update(cx, |p, cx| p.set_value("", window, cx));
        t.quote_text("alpha quote", None, window, cx);
        t.quote_text("beta quote", None, window, cx);
    });
    let chips = thread.read_with(cx, |t, _| t.composer.contexts.clone());
    // B opened first, then A: A's field is the one shown.
    for c in [&chips[1], &chips[0]] {
        let marker = context_marker(c);
        thread.update_in(cx, |t, window, cx| t.open_chip(&marker, window, cx));
    }
    draw(cx);
    let field = cx.update(|window, _| {
        snapshots(window)
            .iter()
            .find(|s| s.label() == Some("Comment on the quote"))
            .map(|s| s.bounds())
    });
    let field = field.expect("A's comment field");
    // The last text drawn is B's (A's comes first): A's field sits above it, under A's own text.
    let beta = cx.debug_bounds("composer-chip-text").expect("B's text");
    assert!(
        field.bottom() <= beta.top(),
        "NOTE_NOT_UNDER_ITS_QUOTE: {field:?} {beta:?}"
    );

    cx.simulate_keystrokes("w h y enter");
    cx.simulate_keystrokes("t e l l enter");
    wait_done(&thread, cx);
    let id = thread.read_with(cx, |t, _| t.thread.as_ref().expect("row").id);
    let s = f.store.lock().expect("store");
    let sent = s.sent_messages(id).expect("read");
    let last = sent.last().expect("a sent message");
    assert!(last.meta.contains(r#""comment":"why""#), "SENT_COMMENT_LOST: {}", last.meta);
}

#[test]
fn a_sent_quote_chip_shows_its_comment_under_the_quote() {
    use super::composer_context::ChipKind;
    use super::sent_message::{SentContext, SentMessage, SentMeta, chips_of};
    let sent = SentMessage {
        meta: Some(SentMeta {
            contexts: vec![SentContext {
                kind: ChipKind::Quote,
                label: "alpha".into(),
                text: "alpha quote".into(),
                thread: None,
                comment: "why".into(),
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let chips = chips_of(&sent);
    assert_eq!(chips[0].text.as_deref(), Some("alpha quote\n\nComment: why"));
}
