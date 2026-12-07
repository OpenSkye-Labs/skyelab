//! The composer's key bindings: the `@` `/` `$` menu's keys, steer, interrupt, stop, stash and the docked question.

use super::composer_state::{
    EditQueued, MenuAccept, MenuClose, MenuDown, MenuUp, PasteInline, SendAlternate, SendQueuedNow,
};
use gpui::{App, KeyBinding};

const INTERRUPT_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-."
} else {
    "ctrl-."
};
const STOP_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-alt-."
} else {
    "ctrl-alt-."
};

const PASTE_INLINE_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-shift-v"
} else {
    "ctrl-shift-v"
};

/// Set on the composer while a menu is open, so its keys reach the menu before the text field.
pub(in crate::workspace) const MENU_CONTEXT: &str = "ComposerMenu";
/// Always set on the prompt's wrapper: the keys only the composer's prompt takes (history).
pub(in crate::workspace) const PROMPT_CONTEXT: &str = "ComposerPrompt";
/// T3's keys: Cmd/Ctrl-Enter is the opposite follow-up action (the field passes it on to the prompt's wrapper), and
/// Cmd/Ctrl-Shift-Enter sends the oldest queued message now (also Ctrl-Enter on macOS, which no other key takes).
const ALTERNATE_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-enter"
} else {
    "ctrl-enter"
};
const QUEUED_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-shift-enter"
} else {
    "ctrl-shift-enter"
};

/// Binds the composer's keys. The menu's override the text field's own up/down/enter/tab/escape: same depth, bound later.
pub(in crate::workspace) fn bind_keys(cx: &mut App) {
    let menu = Some("ComposerMenu > SkyeTextInput");
    cx.bind_keys([
        KeyBinding::new("up", MenuUp, menu),
        KeyBinding::new("down", MenuDown, menu),
        KeyBinding::new("enter", MenuAccept, menu),
        KeyBinding::new("tab", MenuAccept, menu),
        KeyBinding::new("escape", MenuClose, menu),
        KeyBinding::new(ALTERNATE_KEY, SendAlternate, Some(PROMPT_CONTEXT)),
        KeyBinding::new(QUEUED_KEY, SendQueuedNow, Some(super::thread::CONTEXT)),
        KeyBinding::new("alt-up", EditQueued, Some("ComposerPrompt > SkyeTextInput")),
        // T3's inline paste: long text goes into the prompt instead of becoming a file.
        KeyBinding::new(PASTE_INLINE_KEY, PasteInline, Some(PROMPT_CONTEXT)),
        // Stop has no button (T3 has none either): the palette and this key.
        KeyBinding::new(
            INTERRUPT_KEY,
            super::thread::Interrupt,
            Some(super::thread::CONTEXT),
        ),
        KeyBinding::new(STOP_KEY, super::thread::Stop, Some(super::thread::CONTEXT)),
        KeyBinding::new(
            crate::workspace::ask_dock::FOCUS_QUESTION_KEY,
            crate::workspace::ask_dock::FocusQuestion,
            Some(super::thread::CONTEXT),
        ),
        KeyBinding::new(
            super::composer_stash::STASH_KEY,
            super::composer_stash::StashPrompt,
            Some(super::thread::CONTEXT),
        ),
    ]);
    if cfg!(target_os = "macos") {
        cx.bind_keys([KeyBinding::new(
            "ctrl-enter",
            SendQueuedNow,
            Some(super::thread::CONTEXT),
        )]);
    }
    super::composer_draft::bind_keys(cx);
    super::composer_voice::bind_keys(cx);
    super::composer_suggest::bind_keys(cx);
    super::composer_picker_keys::bind_keys(cx);
}

impl super::thread::ThreadView {
    /// The key that sends the prompt as it stands under the Send shortcut setting (a multi-line draft may need ⌘),
    /// spelled for this platform.
    pub(in crate::workspace) fn send_key(&self, cx: &App) -> String {
        let prefs = crate::workspace::thread_extras::prefs::get(cx);
        if prefs
            .send_shortcut
            .enter_sends(&self.prompt.read(cx).value())
        {
            "↩".to_owned()
        } else {
            crate::ui::keys("⌘↩")
        }
    }
}
