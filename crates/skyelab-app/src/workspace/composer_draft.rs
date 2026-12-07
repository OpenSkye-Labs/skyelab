//! The composer's draft, kept in the store per thread (and per project for a "New thread" tab), so it survives switching
//! threads and restarts; prompt history (ArrowUp/ArrowDown walk this thread's earlier prompts); and what a new thread
//! takes from Settings → Threads.

use crate::workspace::thread::ThreadView;
use crate::workspace::thread_model::Item;
use crate::workspace::{SharedStore, lock};
use gpui::{
    App, AppContext as _, Context, Focusable as _, KeyBinding, SharedString, Window, actions,
};
use skyelab_agent::Attachment;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

actions!(skyelab, [HistoryUp, HistoryDown]);

/// Up and Down in the prompt. When the history doesn't take the key, it goes on to the menu or the text field.
pub(in crate::workspace) fn bind_keys(cx: &mut App) {
    let input = Some("ComposerPrompt > SkyeTextInput");
    cx.bind_keys([
        KeyBinding::new("up", HistoryUp, input),
        KeyBinding::new("down", HistoryDown, input),
    ]);
}

type Files = Vec<(String, Vec<u8>)>;

/// Draft writes, latest first: each write stores the newest pending text (and files) of every owner, so writes that
/// finish out of order can't leave an older draft behind, and a new thread's switch from its project's draft to its
/// own can't drop the project's pending clear.
#[derive(Default, Clone)]
struct Saver {
    text: Arc<Mutex<HashMap<String, String>>>,
    files: Arc<Mutex<HashMap<String, Files>>>,
    write: Arc<Mutex<()>>,
}

/// One saver per store, shared by every view on it: a draft read waits for (or sees) any other view's pending write of
/// the same owner, so a draft moved away and cleared there is never read back from the store before its clear lands.
#[derive(Default)]
struct SharedSaver(HashMap<usize, Saver>);

impl gpui::Global for SharedSaver {}

impl Saver {
    /// `owner`'s draft as the next flush will leave it: a pending text or files win over the stored ones. Holding the
    /// write lock, so a flush under way finishes first.
    fn read(&self, store: &SharedStore, owner: &str) -> anyhow::Result<skyelab_store::Draft> {
        let _held = lock(&self.write)?;
        let mut draft = lock(store)?.draft(owner)?;
        if let Some(text) = lock(&self.text)?.get(owner) {
            draft.text = text.clone();
        }
        if let Some(files) = lock(&self.files)?.get(owner) {
            draft.files = files.clone();
        }
        Ok(draft)
    }

    fn flush(&self, store: &SharedStore) -> anyhow::Result<()> {
        let _held = lock(&self.write)?;
        let text = std::mem::take(&mut *lock(&self.text)?);
        for (owner, text) in text {
            lock(store)?.set_draft_text(&owner, &text)?;
        }
        let files = std::mem::take(&mut *lock(&self.files)?);
        for (owner, files) in files {
            lock(store)?.set_draft_files(&owner, &files)?;
        }
        Ok(())
    }
}

#[derive(Default)]
pub(crate) struct ComposerExtras {
    saver: Saver,
    /// The text and files (name, size) as last saved, to notice a change.
    saved_text: String,
    saved_files: Vec<(String, usize)>,
    /// The history entry shown: its index among this thread's prompts, and its text.
    history: Option<(usize, String)>,
    /// Prompts sent since the app started that carried chips: the sent text → what was typed, and the chips. Recall
    /// brings them back as chips (an older prompt comes back as the text it sent).
    pub sent_chips: Vec<(String, String, Vec<super::composer_context::ContextChip>)>,
    /// The chips the shown history entry brought back, which leave with it.
    pub recalled: Vec<u64>,
    /// The open quote chip's comment field: the chip's id, the field, and its edits feeding the chip.
    pub quote_note: Option<(u64, gpui::Entity<crate::ui::TextInput>, gpui::Subscription)>,
    /// The thread this one was forked or handed off from: its id, and the link's label ("Forked from …" or
    /// "Continued from …").
    pub forked_from: Option<(i64, SharedString)>,
    /// Claude's suggested next prompt (Labs, `composer_suggest.rs`), shown as the empty prompt's placeholder.
    pub suggestion: Option<SharedString>,
    /// A turn ended and no message followed yet: only then may its guess arrive (one landing after a queued send
    /// would show the old turn's guess once the new one ends).
    pub suggestion_open: bool,
    /// A draft started from the Pull requests page: the PR its row links once the first message saves it.
    pub pending_pr: Option<String>,
}

/// A shown prompt as the composer can hold it again: without its "Attached: …" line (`None` for files alone).
pub(in crate::workspace) fn recallable(shown: &str) -> Option<&str> {
    if shown.starts_with("Attached: ") {
        return None;
    }
    let text = shown.split("\n\nAttached: ").next().unwrap_or(shown).trim();
    (!text.is_empty()).then_some(text)
}

impl ThreadView {
    fn draft_owner(&self) -> String {
        match &self.thread {
            Some(t) => format!("thread:{}", t.id),
            None => format!("project:{}", self.project_id),
        }
    }

    /// Set up once the view exists: a new thread's defaults, the stored draft, the files' saver and a fork's source.
    pub(in crate::workspace) fn init_extras(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.thread.is_none() {
            // A new thread's cwd is its project's folder, the key of that project's own defaults.
            let prefs = crate::workspace::thread_extras::prefs::get(cx);
            self.mode = crate::workspace::thread_extras::prefs::new_thread_mode(&prefs, &self.cwd);
            self.wt.use_worktree = prefs.for_project(&self.cwd).new_worktree;
        }
        // The text and files change in many places (typing, sending, a refused send put back): one check after any
        // change saves them.
        self._subs
            .push(cx.observe_self(|this, cx| this.save_draft(cx)));
        // shortcut: keyed by the store's address, so a store dropped and another made at that address shares its
        // (by then empty) saver; key by a store id if stores ever come and go while the app runs.
        let key = Arc::as_ptr(&self.backend.store) as usize;
        let shared = cx.default_global::<SharedSaver>();
        self.composer.extras.saver = shared.0.entry(key).or_default().clone();
        self.init_stash(cx);
        let (store, owner) = (self.backend.store.clone(), self.draft_owner());
        let saver = self.composer.extras.saver.clone();
        let source = self
            .thread
            .as_ref()
            .and_then(|t| Some((t.forked_from?, t.account_id.clone())));
        let task = cx.background_spawn(async move {
            let s = lock(&store)?;
            let title = match source {
                Some((id, account)) => s.thread(id)?.map(|t| {
                    // A fork keeps its source's account; a handoff runs under the other provider's.
                    let handoff = t.account_id != account;
                    (
                        id,
                        crate::workspace::thread_extras::fork::forked_label(&t.title, handoff),
                    )
                }),
                None => None,
            };
            drop(s);
            anyhow::Ok((saver.read(&store, &owner)?, title))
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok((draft, source)) = task.await else {
                return;
            };
            let _ = this.update_in(cx, |this, window, cx| {
                this.composer.extras.forked_from = source;
                // Typed meanwhile: what the user has now wins.
                let empty =
                    this.prompt.read(cx).value().is_empty() && this.composer.attachments.is_empty();
                if !empty || draft.is_empty() {
                    return cx.notify();
                }
                // Read back through the same checks as an attached file.
                this.composer.attachments = draft
                    .files
                    .into_iter()
                    .filter_map(|(name, data)| Attachment::new(name, data).ok())
                    .collect();
                this.composer.extras.saved_files = this.file_marks();
                // Context chips aren't saved with a draft: theirs come back as their labels.
                let text = super::composer_inline::unmarked(&draft.text, true);
                this.composer.extras.saved_text = text.clone();
                this.set_prompt(text, window, cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn file_marks(&self) -> Vec<(String, usize)> {
        let files = &self.composer.attachments;
        files
            .iter()
            .map(|a| (a.name.clone(), a.data.len()))
            .collect()
    }

    /// Stores what changed since the last save (sending empties the composer, which removes the draft).
    pub(in crate::workspace) fn save_draft(&mut self, cx: &mut Context<Self>) {
        // A review draft from the Pull requests page isn't the project's new-thread draft: saving it would replace that.
        if self.thread.is_none() && self.composer.extras.pending_pr.is_some() {
            return;
        }
        // Another machine's draft: its project id names a project there, never one of this store's.
        if self.remote.is_some() {
            return;
        }
        let text = self.prompt.read(cx).value();
        if *text != *self.composer.extras.saved_text {
            self.composer.extras.saved_text = text.to_string();
            let pending = &self.composer.extras.saver.text;
            let mut pending = pending.lock().unwrap_or_else(|e| e.into_inner());
            pending.insert(self.draft_owner(), text.to_string());
            drop(pending);
            self.write_draft(cx);
        }
        let marks = self.file_marks();
        if marks == self.composer.extras.saved_files {
            return;
        }
        self.composer.extras.saved_files = marks;
        let files = self.composer.attachments.iter();
        let files = files.map(|a| (a.name.clone(), a.data.clone())).collect();
        let pending = &self.composer.extras.saver.files;
        let mut pending = pending.lock().unwrap_or_else(|e| e.into_inner());
        pending.insert(self.draft_owner(), files);
        drop(pending);
        self.write_draft(cx);
    }

    fn write_draft(&mut self, cx: &mut Context<Self>) {
        let (saver, store) = (
            self.composer.extras.saver.clone(),
            self.backend.store.clone(),
        );
        self.in_background(cx, move || saver.flush(&store));
    }

    /// Writes what is still pending (the app is quitting).
    pub(in crate::workspace) fn draft_flush(&self) -> impl FnOnce() + Send + use<> {
        let (saver, store) = (
            self.composer.extras.saver.clone(),
            self.backend.store.clone(),
        );
        move || drop(saver.flush(&store))
    }

    /// This thread's earlier prompts, oldest first, repeats folded.
    fn history_entries(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for item in &self.items {
            if let Item::Prompt(t) | Item::Steer(t) = item
                && let Some(t) = recallable(t)
                && out.last().is_none_or(|l| l != t)
            {
                out.push(t.to_owned());
            }
        }
        out
    }

    /// The history entry the prompt shows, if it still shows it unedited.
    fn shown_entry(&self, cx: &App) -> Option<usize> {
        let now = self.prompt.read(cx).value();
        let (i, text) = self.composer.extras.history.as_ref()?;
        (*text == *now).then_some(*i)
    }

    fn show_entry(
        &mut self,
        entry: Option<(usize, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let recalled = std::mem::take(&mut self.composer.extras.recalled);
        self.composer.contexts.retain(|c| !recalled.contains(&c.id));
        let sent = entry.as_ref().map(|(_, t)| t.clone()).unwrap_or_default();
        let held = self
            .composer
            .extras
            .sent_chips
            .iter()
            .rev()
            .find(|(k, ..)| *k == sent);
        let (text, chips) = match held {
            Some((_, typed, chips)) => (typed.clone(), chips.clone()),
            None => (sent, Vec::new()),
        };
        // Checked again (`add_context`): a thread or PR chip comes back only on the account it was picked under.
        // Never past the cap, where a push would drop one of the user's own chips.
        let room =
            super::composer_context::MAX_CONTEXTS.saturating_sub(self.composer.contexts.len());
        if chips.len() > room {
            self.composer.notice = Some(
                "Some of that message's context didn't come back: the composer already holds as many chips as it \
                 can."
                    .into(),
            );
        }
        // Each chip gets a new id and the typed text's markers follow it (as a stash restore does); a refused chip's
        // marker, and a file's (recall brings no files back), reads as its name.
        let mut ids = Vec::new();
        for c in chips.into_iter().take(room) {
            let (old, thread) = (c.id, c.thread);
            let Some(id) = self.add_context(c.kind, c.label, c.text, c.bound, cx) else {
                continue;
            };
            self.composer.extras.recalled.push(id);
            if let Some(chip) = self.composer.contexts.iter_mut().find(|x| x.id == id) {
                chip.thread = thread; // its hover card
                ids.push((
                    old.to_string(),
                    super::composer_inline::context_marker(chip),
                ));
            }
        }
        let text = super::composer_inline::remap(&text, |m| {
            let found = ids.iter().find(|(old, _)| !m.file && old == m.id);
            found.map(|(_, new)| new.clone())
        });
        self.composer.extras.history = entry.map(|(i, _)| (i, text.clone()));
        self.set_prompt(text, window, cx);
        cx.notify();
    }

    /// Whether the key is ours: the prompt has focus and no menu (nor the stash list) is open.
    fn history_key(&self, window: &Window, cx: &App) -> bool {
        self.composer.menu.is_none()
            && self.composer.stash_open.is_none()
            && self.prompt.read(cx).focus_handle(cx).is_focused(window)
    }

    /// ArrowUp: in an empty prompt, the newest earlier prompt; on a shown one's first line, the one before it.
    pub(in crate::workspace) fn history_up(
        &mut self,
        _: &HistoryUp,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (text, cursor) = {
            let p = self.prompt.read(cx);
            (p.value(), p.cursor())
        };
        let entries = self.history_entries();
        let target = match self.shown_entry(cx) {
            Some(i) if !text.get(..cursor).unwrap_or(&text).contains('\n') => i.checked_sub(1),
            None if text.is_empty() => entries.len().checked_sub(1),
            _ => None,
        };
        match target.filter(|_| self.history_key(window, cx)) {
            Some(i) => self.show_entry(Some((i, entries[i].clone())), window, cx),
            None => cx.propagate(),
        }
    }

    /// ArrowDown on a shown prompt's last line: the next newer one, then back to an empty prompt.
    pub(in crate::workspace) fn history_down(
        &mut self,
        _: &HistoryDown,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (text, cursor) = {
            let p = self.prompt.read(cx);
            (p.value(), p.cursor())
        };
        let on_last_line = !text.get(cursor..).unwrap_or_default().contains('\n');
        match self
            .shown_entry(cx)
            .filter(|_| on_last_line && self.history_key(window, cx))
        {
            Some(i) => {
                let next = self
                    .history_entries()
                    .get(i + 1)
                    .cloned()
                    .map(|t| (i + 1, t));
                self.show_entry(next, window, cx)
            }
            None => cx.propagate(),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn recallable_drops_the_files_line() {
        assert_eq!(
            super::recallable("fix it\n\nAttached: a.png"),
            Some("fix it")
        );
        assert_eq!(super::recallable("Attached: a.png"), None);
        assert_eq!(super::recallable("plain"), Some("plain"));
    }
}
