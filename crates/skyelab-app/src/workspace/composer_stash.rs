//! The prompt stash (T3's `ComposerStashMenu`): mod+s sets the composer's text, files and chips aside and empties it;
//! a "Stash" tab on the composer's shoulder opens the list to restore (append after what is typed) or delete one.
//!
//! One list for the whole app, newest first, at most [`MAX`] (T3's). Each entry is a draft owned by `stash:<ms>`: its
//! text is [`Stashed`] as JSON, its files the draft's files. Every thread view draws from the [`PromptStash`] global.

use super::composer_context::ChipKind;
use super::composer_context::MAX_CONTEXTS;
use super::lock;
use super::thread::ThreadView;
use crate::ui;
use gpui::{App, AppContext as _, Context, Global, SharedString, Window, actions};
use serde::{Deserialize, Serialize};
use skyelab_agent::Attachment;
use std::path::PathBuf;

actions!(skyelab, [StashPrompt]);

pub(in crate::workspace) const STASH_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-s"
} else {
    "ctrl-s"
};
pub(super) const SHORTCUT: &str = if cfg!(target_os = "macos") {
    "⌘S"
} else {
    "Ctrl+S"
};
const PREFIX: &str = "stash:";
/// T3 keeps 20; a 21st drops the oldest.
const MAX: usize = 20;
const SNIPPET_CHARS: usize = 90;

/// What a stash entry's draft text holds.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Stashed {
    text: String,
    #[serde(default)]
    chips: Vec<Chip>,
    /// The account the composer ran on, kept as a record. A restore brings everything back on any account, as T3's
    /// does; only chips naming a thread (`bound`) are checked again.
    #[serde(default)]
    account: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Chip {
    /// Its id in the stashed text's marker; an entry from before inline chips has none.
    #[serde(default)]
    id: Option<u64>,
    kind: ChipKind,
    label: String,
    text: String,
    /// Checked again on restore (`push_context`), so a rebind since keeps another account's thread out.
    bound: Option<(String, PathBuf)>,
    /// A quote's comment.
    #[serde(default)]
    comment: String,
    /// A whole-reply quote's text as drawn, for "Go to source".
    #[serde(default)]
    source: Option<String>,
    /// The quoted timeline row, held only in memory: a save that fails puts the chip back with it, and a stored entry
    /// never needs it.
    #[serde(skip)]
    row: Option<u64>,
}

impl Stashed {
    fn parse(raw: String) -> Self {
        // An entry this build can't read (a newer chip kind) gives back only its text: its chips and account stay out.
        #[derive(Deserialize)]
        struct TextOnly {
            text: String,
        }
        serde_json::from_str(&raw).unwrap_or_else(|_| Stashed {
            text: match serde_json::from_str::<TextOnly>(&raw) {
                Ok(t) => t.text,
                Err(_) if raw.trim_start().starts_with('{') => String::new(),
                Err(_) => raw,
            },
            ..Default::default()
        })
    }
}

/// One entry as the menu lists it.
#[derive(Debug, Clone)]
pub(crate) struct StashRow {
    pub owner: String,
    pub snippet: SharedString,
    pub files: usize,
    pub bytes: usize,
    pub chips: usize,
    pub at: i64,
}

/// The stash's entries, shared by every thread view; set again after each change.
#[derive(Default)]
pub(crate) struct PromptStash {
    rows: Vec<StashRow>,
}

impl Global for PromptStash {}

impl PromptStash {
    pub(crate) fn rows(cx: &App) -> &[StashRow] {
        cx.try_global::<Self>().map_or(&[], |s| &s.rows)
    }
}

fn snippet(s: &Stashed, files: usize) -> SharedString {
    let text = super::composer_inline::unmarked(&s.text, false);
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if !flat.is_empty() {
        return match flat.char_indices().nth(SNIPPET_CHARS) {
            Some((at, _)) => format!("{}…", &flat[..at]).into(),
            None => flat.into(),
        };
    }
    match (s.chips.first(), files) {
        (Some(c), _) => format!("({})", c.label).into(),
        (None, 1) => "(1 file)".into(),
        (None, 0) => "(empty)".into(),
        (None, n) => format!("({n} files)").into(),
    }
}

/// `typed`, then `stashed` after a blank line.
fn appended(typed: &str, stashed: &str) -> String {
    match (typed.trim().is_empty(), stashed.is_empty()) {
        (true, _) => stashed.to_owned(),
        (false, true) => typed.to_owned(),
        (false, false) => format!("{}\n\n{stashed}", typed.trim_end()),
    }
}

impl ThreadView {
    /// Loads the list once per app, and redraws this view when it changes.
    pub(in crate::workspace) fn init_stash(&mut self, cx: &mut Context<Self>) {
        self._subs
            .push(cx.observe_global::<PromptStash>(|_, cx| cx.notify()));
        if !cx.has_global::<PromptStash>() {
            cx.set_global(PromptStash::default());
            self.reload_stash(cx);
        }
    }

    fn reload_stash(&mut self, cx: &mut Context<Self>) {
        let store = self.backend.store.clone();
        let task = cx.background_spawn(async move { lock(&store)?.drafts_with_prefix(PREFIX) });
        cx.spawn(async move |this, cx| {
            let result = task.await.map(|rows| {
                (rows.into_iter())
                    .map(|r| {
                        let stashed = Stashed::parse(r.text);
                        StashRow {
                            snippet: snippet(&stashed, r.files),
                            chips: stashed.chips.len(),
                            owner: r.owner,
                            files: r.files,
                            bytes: r.bytes,
                            at: r.updated_at,
                        }
                    })
                    .collect()
            });
            let _ = this.update(cx, |this, cx| match result {
                Ok(rows) => cx.set_global(PromptStash { rows }),
                Err(e) => this.show_error(e, cx),
            });
        })
        .detach();
    }

    /// mod+s: sets the composer aside and empties it. An empty composer restores a lone entry, or opens the list.
    pub(in crate::workspace) fn stash_prompt(
        &mut self,
        _: &StashPrompt,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = self.prompt.read(cx).value().to_string();
        let account = self.composer_account().map(|a| a.id);
        // Only the chips in the text: a deleted one stays out.
        let live: Vec<u64> = self.chips_in(&text).iter().map(|c| c.id).collect();
        let composer = &mut self.composer;
        if text.trim().is_empty() && composer.attachments.is_empty() {
            // One held: restored directly (T3's); more open the list.
            if let ([row], None) = (PromptStash::rows(cx), composer.stash_open) {
                return self.restore_stash(row.owner.clone(), window, cx);
            }
            composer.stash_open = match composer.stash_open {
                Some(_) => None,
                None => Some(0),
            };
            return cx.notify();
        }
        if self.read_only {
            return;
        }
        let stashed = Stashed {
            text,
            chips: (composer.contexts.drain(..))
                .filter(|c| live.contains(&c.id))
                .map(|c| Chip {
                    id: Some(c.id),
                    kind: c.kind,
                    label: c.label.to_string(),
                    text: c.text,
                    bound: c.bound,
                    comment: c.comment,
                    source: c.source,
                    row: c.row,
                })
                .collect(),
            account,
        };
        let files: Vec<(String, Vec<u8>)> = (composer.attachments.drain(..))
            .map(|a| (a.name, a.data))
            .collect();
        composer.stash_open = None;
        self.prompt.update(cx, |p, cx| p.set_value("", window, cx));
        cx.notify();
        let json = match serde_json::to_string(&stashed) {
            Ok(json) => json,
            Err(e) => return self.put_back(stashed, files, Some(e.into()), window, cx),
        };
        let store = self.backend.store.clone();
        let written = files.clone();
        let task = cx.background_spawn(async move {
            let mut s = lock(&store)?;
            let rows = s.drafts_with_prefix(PREFIX)?;
            // Owners are unique: two stashes in one millisecond must not replace each other.
            let last = rows
                .iter()
                .filter_map(|r| r.owner.strip_prefix(PREFIX)?.parse::<i64>().ok())
                .max();
            let owner = format!("{PREFIX}{}", ui::now_ms().max(last.map_or(0, |l| l + 1)));
            s.set_draft_text(&owner, &json)?;
            if let Err(e) = s.set_draft_files(&owner, &written) {
                s.delete_draft(&owner)?;
                return Err(e);
            }
            // The entry is stored: a failed trim must not put it back in the composer too.
            for old in rows.iter().skip(MAX - 1) {
                let _ = s.delete_draft(&old.owner);
            }
            anyhow::Ok(())
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            let _ = this.update_in(cx, |this, window, cx| match result {
                Ok(()) => this.reload_stash(cx),
                // Not stored: it goes back into the composer rather than being lost.
                Err(e) => this.put_back(stashed, files, Some(e), window, cx),
            });
        })
        .detach();
    }

    /// Takes the entry out of the stash and appends it to the composer.
    pub(in crate::workspace) fn restore_stash(
        &mut self,
        owner: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.composer.stash_open = None;
        cx.notify();
        if self.read_only {
            return;
        }
        // Check the caps before taking it out: past them a chip or a file would be lost, or the send refused. The
        // thread's own caps (a remote thread's are the wire's) and the bytes too, or a send past them clears the
        // composer and is then refused.
        let row = PromptStash::rows(cx).iter().find(|r| r.owner == owner);
        let (chips, files, bytes) = row.map_or((0, 0, 0), |r| (r.chips, r.files, r.bytes));
        let (max_files, max_bytes) = self.attachment_caps();
        let composer = &mut self.composer;
        let held: usize = composer.attachments.iter().map(|a| a.data.len()).sum();
        if composer.contexts.len() + chips > MAX_CONTEXTS
            || composer.attachments.len() + files > max_files
            || held + bytes > max_bytes
        {
            composer.notice = Some(
                format!(
                    "Remove some chips or files first: a message carries up to {MAX_CONTEXTS} chips and \
                     {max_files} files of {} MB in all.",
                    max_bytes >> 20
                )
                .into(),
            );
            return;
        }
        let store = self.backend.store.clone();
        let task = cx.background_spawn(async move { lock(&store)?.take_draft(&owner) });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                match result {
                    Ok(d) => this.put_back(Stashed::parse(d.text), d.files, None, window, cx),
                    Err(e) => this.show_error(e, cx),
                }
                this.reload_stash(cx);
            });
        })
        .detach();
    }

    pub(in crate::workspace) fn delete_stash(&mut self, owner: String, cx: &mut Context<Self>) {
        let store = self.backend.store.clone();
        let task = cx.background_spawn(async move { lock(&store)?.delete_draft(&owner) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                if let Err(e) = result {
                    this.show_error(e, cx);
                }
                this.reload_stash(cx);
            });
        })
        .detach();
    }

    fn put_back(
        &mut self,
        stashed: Stashed,
        files: Vec<(String, Vec<u8>)>,
        error: Option<anyhow::Error>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use super::composer_inline::{context_marker, file_href, file_marker, remap};
        // Read back through the same checks as an attached file; a name the composer has already gets a new one, and
        // its chips follow it.
        let mut renamed = Vec::new(); // (the old marker's file part, the new marker)
        for (name, data) in files {
            let Ok(mut a) = Attachment::new(name, data) else {
                continue;
            };
            if super::composer_inline::inline_file(&a) {
                let unique = self.unique_file_name(a.name.clone());
                renamed.push((file_href(&a.name), file_marker(&unique)));
                a.name = unique;
            }
            self.composer.attachments.push(a);
        }
        // A chip picked under a binding (thread, PR, issue, side chat) passes `chip_allowed` again, now. Each gets a
        // new id, its markers with it; a refused one's markers go.
        let (mut left_out, mut ids, mut old_entry) = (0, Vec::new(), Vec::new());
        for c in stashed.chips {
            let bound = c.bound.is_some();
            let added = self.add_context(c.kind, c.label.clone().into(), c.text, c.bound, cx);
            let new = added.and_then(|id| self.composer.contexts.iter_mut().find(|c| c.id == id));
            let new = new.map(|n| {
                n.comment = c.comment;
                n.source = c.source;
                n.row = c.row;
                &*n
            });
            let new = new.map(context_marker).unwrap_or_default();
            match c.id {
                Some(id) => ids.push((id.to_string(), new)),
                // An entry from before inline chips: its chips go after its text.
                None if !new.is_empty() => old_entry.push(new),
                None => {}
            }
            left_out += usize::from(added.is_none() && bound);
        }
        let text = remap(&stashed.text, |m| {
            let map = if m.file { &renamed } else { &ids };
            map.iter()
                .find(|(old, _)| old == m.id)
                .map(|(_, new)| new.clone())
        });
        let text = [text.trim().to_owned()].into_iter().chain(old_entry);
        let text = text.filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
        let text = appended(&self.prompt.read(cx).value(), &text);
        self.set_prompt(text, window, cx);
        if left_out > 0 {
            self.composer.notice = Some(
                format!("{left_out} chip(s) left out: they were picked under another account.")
                    .into(),
            );
        }
        if let Some(e) = error {
            self.show_error(e, cx);
        }
        self.focus_prompt(window, cx);
        cx.notify();
    }

    /// Up/Down/Enter/Esc while the list is open (the `@` menu's keys). `false`: it isn't open.
    pub(in crate::workspace) fn stash_key(
        &mut self,
        key: StashKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(selected) = self.composer.stash_open else {
            return false;
        };
        let rows = PromptStash::rows(cx);
        match key {
            StashKey::Move(by) if !rows.is_empty() => {
                let n = rows.len() as isize;
                self.composer.stash_open = Some((selected as isize + by).rem_euclid(n) as usize);
            }
            StashKey::Move(_) => {}
            StashKey::Close => self.composer.stash_open = None,
            StashKey::Accept => match rows.get(selected).map(|r| r.owner.clone()) {
                Some(owner) => self.restore_stash(owner, window, cx),
                None => self.composer.stash_open = None,
            },
        }
        cx.notify();
        true
    }
}

/// A list key, from the `@` menu's actions.
#[derive(Clone, Copy)]
pub(in crate::workspace) enum StashKey {
    Move(isize),
    Accept,
    Close,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appended_and_snippet() {
        assert_eq!(appended("now  \n", "stashed"), "now\n\nstashed");
        assert_eq!(appended(" ", "stashed"), "stashed");
        assert_eq!(appended("now", ""), "now");
        let s = |text: &str| Stashed {
            text: text.into(),
            ..Default::default()
        };
        assert_eq!(snippet(&s(" a\n\nb "), 0), "a b");
        assert_eq!(snippet(&s(""), 2), "(2 files)");
        assert_eq!(snippet(&s(&"x".repeat(100)), 0).chars().count(), 91);
        assert_eq!(Stashed::parse("not json".into()).text, "not json");
    }

    #[test]
    fn unreadable_entry_gives_back_only_its_text() {
        let raw = r#"{"text":"mine","chips":[{"kind":"FutureKind","label":"a","text":"ACME_ONLY","bound":null}],"account":"acme"}"#;
        let s = Stashed::parse(raw.into());
        assert_eq!(s.text, "mine");
        assert!(s.chips.is_empty());
        assert_eq!(Stashed::parse(r#"{"broken"#.into()).text, "");
    }
}
