//! The thread view's small setters and getters: accounts, PR link, focus, title, folded tool rows.

use super::ThreadView;
use super::ThreadViewEvent;
use gpui::{App, Context, Focusable as _, SharedString, Window};
use skyelab_core::AccountsConfig;

impl ThreadView {
    /// Accounts changed on disk (Settings saved). Used for the next start and the badge.
    pub fn set_config(&mut self, config: AccountsConfig, cx: &mut Context<Self>) {
        self.config = config;
        let old = self.composer_account().map(|a| a.id);
        self.folder_account = self.config.thread_account(&self.cwd, None).ok().cloned();
        if self.composer_account().map(|a| a.id) != old {
            // Another account now: its own default model and provider model lists.
            (
                self.composer.account_model,
                self.composer.codex_models,
                self.composer.cursor_models,
                self.composer.antigravity_models,
            ) = (None, None, None, None);
            self.load_account_model(cx);
        }
        self.resume_refused = None; // the next send checks the new bindings again
        self.drop_unbound_chips(cx);
        if self.needs_binding && self.folder_account.is_some() {
            self.needs_binding = false;
        }
        cx.notify();
    }

    /// The account this thread runs under now, checked in its folder: its own, the one a delegated or outside start
    /// asked for, or a new thread's default ([`skyelab_core::AccountsConfig::thread_account`]).
    pub(in crate::workspace) fn run_account(&self) -> Result<skyelab_core::Account, String> {
        let stored = (self.thread.as_ref().map(|t| t.account_id.as_str()))
            .or(self.required_account.as_deref());
        if let Some(why) = self
            .thread
            .as_ref()
            .and_then(crate::workspace::thread::history_refusal)
        {
            return Err(why);
        }
        (self.config.thread_account(&self.cwd, stored).cloned())
            .map_err(|e| super::resume::refusal_text(stored, &e))
    }

    /// The account a terminal or script for this thread runs under: the thread's own, or a draft's project default
    /// (never the first account: an unbound draft's terminal gets no account's credentials).
    pub(in crate::workspace) fn launch_account(&self) -> Option<String> {
        match &self.thread {
            Some(t) => Some(t.account_id.clone()),
            None => self.config.default_for(&self.cwd).map(|a| a.id.clone()),
        }
    }

    /// A PR was opened from this thread (already stored on its row).
    pub fn set_pr_url(&mut self, url: Option<String>, cx: &mut Context<Self>) {
        if let Some(t) = self.thread.as_mut() {
            t.pr_url = url;
            t.pr_state = None; // the store clears it with the link
            cx.emit(ThreadViewEvent::PrLinked);
            cx.notify();
        }
    }

    pub fn focus_prompt(&self, window: &mut Window, cx: &mut App) {
        self.prompt.read(cx).focus_handle(cx).focus(window, cx);
    }

    /// Where the focus lands in this thread when the focused control went away (`Workspace::land_focus`): the
    /// docked ask's Deny when the focus was in this thread (`to_card`), so a stray Return can only refuse; else the
    /// prompt.
    pub(in crate::workspace) fn land(&mut self, to_card: bool, window: &mut Window, cx: &mut App) {
        if to_card && self.dock().is_some() && self.ask_focus.is_rendered(window) {
            self.ask_focus.focus(window, cx);
        } else {
            self.focus_prompt(window, cx);
            self.card_follows = to_card
                && self.prompt.read(cx).value().is_empty()
                && self.composer.attachments.is_empty();
        }
    }

    /// A card arrived. If `land` left the focus on the empty composer waiting for it (`card_follows`) and the prompt
    /// still has it, empty, the focus moves on to the approval's Deny, drawn with the dock this frame; never to an
    /// Allow, and never into a question, which has no Deny (#219).
    pub(in crate::workspace) fn card_arrived(&mut self, cx: &mut Context<Self>) {
        let follows =
            std::mem::take(&mut self.card_follows) && self.composer.attachments.is_empty();
        if !follows
            || self
                .dock()
                .is_none_or(|a| a.tool == skyelab_agent::QUESTION_TOOL)
        {
            return;
        }
        let (prompt, ask) = (self.prompt.clone(), self.ask_focus.clone());
        // A window that no longer shows this thread fails the update and keeps its own focus.
        let _ = self.window.update(cx, |_, window, cx| {
            let p = prompt.read(cx);
            if p.focus_handle(cx).is_focused(window) && p.value().is_empty() {
                ask.focus(window, cx);
            }
        });
    }

    /// Puts `text` (an `@path ` mention) at the prompt's caret, after a space when the caret follows a word, and
    /// focuses the prompt.
    pub fn insert_mention(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.insert_at_caret(text, window, cx);
        self.focus_prompt(window, cx);
        cx.notify();
    }

    /// Puts `text` at the prompt's caret, after a space when the caret follows a word.
    pub(in crate::workspace) fn insert_at_caret(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (value, caret) = {
            let p = self.prompt.read(cx);
            (p.value(), p.cursor())
        };
        let after_word = value[..caret.min(value.len())]
            .chars()
            .next_back()
            .is_some_and(|c| !c.is_whitespace());
        let text = if after_word {
            format!(" {text}")
        } else {
            text.to_owned()
        };
        self.prompt.update(cx, |p, cx| {
            p.set_selected_range(caret..caret, cx);
            p.replace(text, window, cx);
        });
    }

    pub fn title(&self) -> SharedString {
        if let Some(r) = &self.remote {
            return r.title.clone();
        }
        match &self.thread {
            Some(t) => t.title.clone().into(),
            None => "New thread".into(),
        }
    }

    /// What the sidebar shows for this thread: its live session's state, or with no session, stopped (the stored row
    /// may still say running from before).
    pub fn is_expanded(&self, tool_id: &str) -> bool {
        self.expanded.contains(tool_id)
    }

    pub fn toggle_tool(&mut self, tool_id: &str, cx: &mut Context<Self>) {
        let opened = !self.expanded.remove(tool_id);
        if opened {
            self.expanded.insert(tool_id.to_owned());
        }
        if let Some(rows) = crate::workspace::timeline_fold::rows_of(&self.items, tool_id) {
            let n = rows.len();
            if opened && n > 0 {
                self.lists.reveal(rows.clone());
            }
            self.lists.splice_anchored(rows, n, cx);
        }
        cx.notify();
    }
}

impl ThreadView {
    /// "Label · id" of the account the thread was started with, from its store row.
    #[cfg(all(test, unix))] // only the unix-only thread tests read it
    pub fn badge(&self) -> Option<gpui::SharedString> {
        let id = &self.thread.as_ref()?.account_id;
        let label = self
            .config
            .accounts
            .iter()
            .find(|a| &a.id == id)
            .map_or("Unknown account", |a| a.label.as_str());
        Some(format!("{label} · {id}").into())
    }
}
