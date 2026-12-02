//! #211.6: a hidden character in the prompt shows as its `⟪…⟫` token, as the timeline's bubble draws it. Up brought a
//! sent prompt back with its zero-width space invisible again, so it was easy to resend unknowingly. Typed, pasted,
//! recalled and restored text all pass `composer_mentions::sync` (a draft restore calls `set_prompt`, as Up does).

use crate::workspace::manage_harness::rig;
use crate::workspace::thread_model::Record;
use gpui::{ClipboardItem, TestAppContext, VisualTestContext};

/// The prompt's value and each token's (text, label).
fn tokens(
    view: &gpui::Entity<crate::workspace::thread::ThreadView>,
    cx: &mut VisualTestContext,
) -> (String, Vec<(String, String)>) {
    view.read_with(cx, |t, cx| {
        let p = t.prompt.read(cx);
        let spans = p
            .tokens()
            .iter()
            .map(|s| (s.token().text().to_string(), s.token().label().to_string()))
            .collect();
        (p.value().to_string(), spans)
    })
}

#[gpui::test]
fn hidden_characters_show_as_tokens_however_they_arrive(cx: &mut TestAppContext) {
    let (r, cx) = rig(cx);
    let id = r.thread("hidden", cx);
    {
        let mut s = r.f.store.lock().expect("lock");
        let (kind, payload) = Record::Prompt("run a\u{200B}b".into()).to_row();
        s.append_event(id, kind, &payload).expect("event");
    }
    let view = r.open(id, cx);
    cx.run_until_parked();
    view.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    let zwsp = ("\u{200B}".to_owned(), "⟪ZWSP⟫".to_owned());

    cx.simulate_keystrokes("up");
    assert_eq!(
        tokens(&view, cx),
        ("run a\u{200B}b".into(), vec![zwsp.clone()]),
        "recalled with Up"
    );

    // Backspace after the token takes the character with it; the text around it stays.
    view.update_in(cx, |t, _, cx| {
        t.prompt.update(cx, |p, cx| p.set_selected_range(8..8, cx))
    });
    cx.simulate_keystrokes("backspace");
    assert_eq!(
        tokens(&view, cx),
        ("run ab".into(), vec![]),
        "deleted as one piece"
    );

    view.update_in(cx, |t, window, cx| {
        t.prompt.update(cx, |p, cx| p.set_value("", window, cx))
    });
    cx.simulate_input("x\u{200B}y");
    assert_eq!(
        tokens(&view, cx),
        ("x\u{200B}y".into(), vec![zwsp.clone()]),
        "typed"
    );

    view.update_in(cx, |t, window, cx| {
        t.prompt.update(cx, |p, cx| p.set_value("", window, cx))
    });
    cx.write_to_clipboard(ClipboardItem::new_string("p\u{202E}q".into()));
    cx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-v"
    } else {
        "ctrl-v"
    });
    cx.run_until_parked();
    assert_eq!(
        tokens(&view, cx),
        (
            "p\u{202E}q".into(),
            vec![("\u{202E}".into(), "⟪RLO⟫".into())]
        ),
        "pasted"
    );
}
