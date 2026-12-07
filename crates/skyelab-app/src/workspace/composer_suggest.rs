//! Suggested next prompt (Labs, T3's docs/user/composer.md): with Settings → Chat → Suggest next prompt on, a Claude
//! launch adds `--prompt-suggestions` and Claude sends a predicted next message after each turn
//! ([`skyelab_agent::Event::Suggestion`]). The empty composer shows it as its placeholder; Tab takes it, Esc drops it.
//! It comes from the thread's own session, so it runs under the thread's account: SkyeLab makes no call of its own,
//! and Claude spends one cached request a turn on it.

use super::thread::ThreadView;
use gpui::{App, Context, KeyBinding, SharedString, Window, actions};

actions!(skyelab, [AcceptSuggestion, DismissSuggestion]);

/// Claude asks for under 20 words; anything far longer isn't a next prompt.
const MAX_CHARS: usize = 500;

pub(in crate::workspace) fn bind_keys(cx: &mut App) {
    let input = Some("ComposerPrompt > SkyeTextInput");
    cx.bind_keys([
        KeyBinding::new("tab", AcceptSuggestion, input),
        KeyBinding::new("escape", DismissSuggestion, input),
    ]);
}

/// Sets the switch a Claude launch reads ([`skyelab_agent::PROMPT_SUGGESTIONS`]) from Settings, right before one.
pub(in crate::workspace) fn arm_launch(cx: &App) {
    let on = crate::workspace::thread_extras::prefs::get(cx).suggest_next_prompt;
    skyelab_agent::PROMPT_SUGGESTIONS.store(on, std::sync::atomic::Ordering::Relaxed);
}

impl ThreadView {
    /// The composer's placeholder with no question docked: a side chat's is short, since the tools panel's lane cut
    /// the full one mid-phrase (#188); a remote thread's names no menu.
    pub(in crate::workspace) fn idle_placeholder(&self) -> &'static str {
        if self.remote.is_some() {
            crate::workspace::thread::remote_link::REMOTE_PLACEHOLDER // no `@` `$` `/` `#` menus there
        } else if self.is_side_chat() {
            "Ask anything"
        } else {
            crate::workspace::thread::PLACEHOLDER
        }
    }

    /// The placeholder with nothing docked: the suggestion when it shows, else the idle one.
    pub(in crate::workspace) fn idle_text(&self, cx: &App) -> SharedString {
        (self.shown_suggestion(cx)).unwrap_or_else(|| self.idle_placeholder().into())
    }

    /// The suggestion as the composer shows it: only in an empty prompt between turns, with nothing docked.
    pub(in crate::workspace) fn shown_suggestion(&self, cx: &App) -> Option<SharedString> {
        let s = self.composer.extras.suggestion.clone()?;
        let idle = !self.turn_running() && !self.starting && self.dock().is_none();
        // The stash list, a menu or dictation owns Tab and Esc while open.
        let keys_free = self.composer.stash_open.is_none()
            && self.composer.menu.is_none()
            && !self.composer.dictation.active();
        let on = crate::workspace::thread_extras::prefs::get(cx).suggest_next_prompt;
        let empty = self.prompt.read(cx).value().is_empty();
        (on && idle && keys_free && empty && !self.read_only).then_some(s)
    }

    /// A turn ended with Claude's guess at the next prompt; a newer one replaces it. Dropped once a message followed.
    pub(in crate::workspace) fn on_suggestion(&mut self, text: String, cx: &mut Context<Self>) {
        let open = std::mem::take(&mut self.composer.extras.suggestion_open);
        if open && crate::workspace::thread_extras::prefs::get(cx).suggest_next_prompt {
            // Agent text: hidden characters show as tokens, and a runaway guess is cut.
            let text: String = skyelab_core::hidden_text::reveal(&text)
                .chars()
                .take(MAX_CHARS)
                .collect();
            self.composer.extras.suggestion = Some(text.into());
            cx.notify();
        }
    }

    pub(in crate::workspace) fn accept_suggestion(
        &mut self,
        _: &AcceptSuggestion,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.shown_suggestion(cx) {
            Some(text) => {
                self.composer.extras.suggestion = None;
                self.set_prompt(text.to_string(), window, cx);
                cx.notify();
            }
            None => cx.propagate(),
        }
    }

    pub(in crate::workspace) fn dismiss_suggestion(
        &mut self,
        _: &DismissSuggestion,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.shown_suggestion(cx) {
            Some(_) => {
                self.composer.extras.suggestion = None;
                cx.notify();
            }
            None => cx.propagate(),
        }
    }
}
