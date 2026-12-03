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
