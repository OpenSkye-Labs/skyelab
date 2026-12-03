//! #262 item 6: Keybindings says where a key works in words, and keeps the raw action ID and context for hover only.

use super::keys::context_words;
use super::*;
use gpui::TestAppContext;

#[test]
fn contexts_read_as_places() {
    assert_eq!(
        context_words("ComposerDictation > SkyeTextInput"),
        "in voice input"
    );
    assert_eq!(
        context_words("ComposerPrompt > SkyeTextInput"),
        "in the prompt"
    );
    assert_eq!(context_words("Thread > Composer"), "in the composer");
    assert_eq!(context_words("BrowserFind"), "in browser find");
    // A rule from the user's file that isn't a plain place stays as written.
    assert_eq!(
        context_words("Editor && !Terminal"),
        "when Editor && !Terminal"
    );
}

#[gpui::test]
fn rows_keep_the_raw_id_for_hover(cx: &mut TestAppContext) {
    cx.update(|cx| {
        init(cx);
        crate::ui::bind_keys(cx);
        crate::keymap::init(None, cx);
    });
    let (view, cx) = cx.add_window_view(|window, cx| {
        Settings::new(None, AccountsConfig::default(), None, window, cx)
    });
    view.update(cx, |v, cx| {
        v.section = Section::Keys;
        v.refresh_keys(cx);
    });
    cx.run_until_parked();
    let name = view.read_with(cx, |v, _| v.keys[0].id.to_string());
    assert!(
        cx.debug_bounds(Box::leak(format!("key-name:{name}").into_boxed_str()))
            .is_some(),
        "the row's name carries its ID for hover"
    );
}

/// Review of #262: the search finds the words a row shows, and a key with no context (⌘Q) names no place.
#[gpui::test]
fn search_reads_the_words_and_a_global_key_names_no_place(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().expect("tempdir");
    let file = dir.path().join("keybindings.toml");
    std::fs::write(
        &file,
        "[[binding]]\nkey = \"f9\"\naction = \"BindFolder\"\ncontext = \"SkyeTextInput\"\n",
    )
    .expect("write");
    cx.update(|cx| {
        init(cx);
        crate::ui::bind_keys(cx);
        cx.bind_keys([gpui::KeyBinding::new("f8", crate::Quit, None)]);
        crate::keymap::init(Some(file.clone()), cx);
    });
    let (view, cx) = cx.add_window_view(|window, cx| {
        Settings::new(None, AccountsConfig::default(), None, window, cx)
    });
    let search = view.read_with(cx, |v, _| v.keys_search.clone());
    view.update(cx, |v, cx| {
        v.section = Section::Keys;
        cx.notify();
    });
    cx.run_until_parked();
    search.update_in(cx, |s, window, cx| s.focus(window, cx));
    cx.simulate_input("field"); // "in a text field": not in the raw name
    cx.run_until_parked();
    let ids: Vec<String> =
        view.read_with(cx, |v, _| v.keys.iter().map(|r| r.id.to_string()).collect());
    assert!(
        ids.iter().any(|i| i == "skyelab::BindFolder"),
        "NOT_FOUND by its words: {ids:?}"
    );

    cx.simulate_keystrokes("backspace backspace backspace backspace backspace");
    cx.simulate_input("quit");
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("key-context:skyelab::Quit:0").is_none(),
        "EMPTY_PLACE: a global key draws a place"
    );
}
