//! The composer's key bindings name our text field's context, never gpui-component's `Input`: on our field a binding
//! in `… > Input` never fires (own UI kit, stage 6c-2). Each lives in a context only the composer sets, so a search
//! field inside a thread doesn't get them. And Send needs no dictation-only binding any more: our read-only field still
//! reports Cmd/Ctrl-Enter (gpui-component's dropped it, lesson 90).

/// Each composer action, the one context its keys bind in, and those keys.
const WANT: &[(&str, &str, &[&str])] = &[
    ("skyelab::MenuUp", "ComposerMenu > SkyeTextInput", &["up"]),
    (
        "skyelab::MenuDown",
        "ComposerMenu > SkyeTextInput",
        &["down"],
    ),
    (
        "skyelab::MenuAccept",
        "ComposerMenu > SkyeTextInput",
        &["enter", "tab"],
    ),
    (
        "skyelab::MenuClose",
        "ComposerMenu > SkyeTextInput",
        &["escape"],
    ),
    (
        "skyelab::HistoryUp",
        "ComposerPrompt > SkyeTextInput",
        &["up"],
    ),
    (
        "skyelab::HistoryDown",
        "ComposerPrompt > SkyeTextInput",
        &["down"],
    ),
    (
        "skyelab::CancelDictation",
        "ComposerDictation > SkyeTextInput",
        // Dictation exists only where the platform has a recognizer.
        if skyelab_speech_sys::SUPPORTED {
            &["escape"]
        } else {
            &[]
        },
    ),
];

/// A keystroke as `ctrl-alt-shift-cmd-key`, so a binding that gained a modifier doesn't pass for the plain key.
fn spelled(k: &gpui::Keystroke) -> String {
    let m = &k.modifiers;
    let mods = [
        (m.control, "ctrl-"),
        (m.alt, "alt-"),
        (m.shift, "shift-"),
        (m.platform, "cmd-"),
    ];
    let prefix: String = mods.iter().filter(|(on, _)| *on).map(|(_, p)| *p).collect();
    format!("{prefix}{}", k.key)
}

#[gpui::test]
fn composer_keys_bind_in_our_text_field_context(cx: &mut gpui::TestAppContext) {
    let bindings: Vec<(String, String, String)> = cx.update(|cx| {
        super::bind_keys(cx);
        let keymap = cx.key_bindings();
        let keymap = keymap.borrow();
        keymap
            .bindings()
            .map(|b| {
                let context = b.predicate().map(|p| p.to_string()).unwrap_or_default();
                let keys: Vec<String> = b.keystrokes().iter().map(|k| spelled(k.inner())).collect();
                (b.action().name().to_owned(), context, keys.join(" "))
            })
            .collect()
    });
    let mut wrong = Vec::new();
    for (action, context, _) in &bindings {
        let theirs = context
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| w == "Input");
        if theirs || (action.ends_with("SendPrompt") && context.contains("ComposerDictation")) {
            wrong.push(format!("{action} in {context}"));
        }
    }
    for (action, context, keys) in WANT {
        let mine: Vec<_> = bindings.iter().filter(|(a, _, _)| a == action).collect();
        let mut have: Vec<&str> = mine.iter().map(|(_, _, k)| k.as_str()).collect();
        have.sort_unstable();
        if have != *keys || mine.iter().any(|(_, c, _)| c != context) {
            wrong.push(format!(
                "{action}: want {keys:?} in {context}, have {mine:?}"
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "composer bindings in the wrong place: {wrong:#?}"
    );
}
