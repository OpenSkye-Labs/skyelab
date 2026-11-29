//! The composer's key bindings name our text field's context, never gpui-component's `Input`: on our field a binding
//! in `… > Input` never fires (own UI kit, stage 6c-2). Each lives in a context only the composer sets, so a search
//! field inside a thread doesn't get them. And Send needs no dictation-only binding any more: our read-only field still
//! reports Cmd/Ctrl-Enter (gpui-component's dropped it, lesson 90).

/// Each composer action and the one context its keys bind in.
const WANT: &[(&str, &str)] = &[
    ("skyelab::MenuUp", "ComposerMenu > SkyeTextInput"),
    ("skyelab::MenuDown", "ComposerMenu > SkyeTextInput"),
    ("skyelab::MenuAccept", "ComposerMenu > SkyeTextInput"),
    ("skyelab::MenuClose", "ComposerMenu > SkyeTextInput"),
    ("skyelab::HistoryUp", "ComposerPrompt > SkyeTextInput"),
    ("skyelab::HistoryDown", "ComposerPrompt > SkyeTextInput"),
    (
        "skyelab::CancelDictation",
        "ComposerDictation > SkyeTextInput",
    ),
];

#[gpui::test]
fn composer_keys_bind_in_our_text_field_context(cx: &mut gpui::TestAppContext) {
    let bindings: Vec<(String, String)> = cx.update(|cx| {
        super::bind_keys(cx);
        let keymap = cx.key_bindings();
        let keymap = keymap.borrow();
        keymap
            .bindings()
            .map(|b| {
                let context = b.predicate().map(|p| p.to_string()).unwrap_or_default();
                (b.action().name().to_owned(), context)
            })
            .collect()
    });
    let mut wrong = Vec::new();
    for (action, context) in &bindings {
        let theirs = context
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| w == "Input");
        if theirs || (action.ends_with("SendPrompt") && context.contains("ComposerDictation")) {
            wrong.push(format!("{action} in {context}"));
        }
    }
    for (action, context) in WANT {
        let mine: Vec<_> = bindings.iter().filter(|(a, _)| a == action).collect();
        if mine.is_empty() || mine.iter().any(|(_, c)| c != context) {
            wrong.push(format!("{action}: want only {context}, have {mine:?}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "composer bindings in the wrong place: {wrong:#?}"
    );
}
