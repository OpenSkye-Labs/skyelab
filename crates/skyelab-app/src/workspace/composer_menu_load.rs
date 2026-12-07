//! Loading a composer menu's rows: `@` files, models, threads and projects; `#` threads and pull requests; `/`
//! commands; `$` skills. Off the UI thread, then ranked (`composer_state.rs`).

use super::super::composer_menu::{self, MenuKind};
use super::super::thread::ThreadView;
use gpui::{AppContext as _, Context};
use std::sync::Arc;
use std::time::Duration;

/// Whether a `#` query looks like words to search for: a code word (`#[derive`, `#!/bin/sh`, `#include <x>`) is
/// never sent to GitHub.
fn searchable(query: &str) -> bool {
    !query.is_empty()
        && query
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// How long the `#` query must rest before gh searches for it.
const SEARCH_DELAY: Duration = Duration::from_millis(300);

impl ThreadView {
    /// The `#` menu's query changed: search the repo's open pull requests for it past the first list, with the same
    /// account's gh. Another machine's thread, or a query that isn't words: none.
    pub(in crate::workspace) fn search_repo_prs(&mut self, cx: &mut Context<Self>) {
        let query = match self.composer.menu.as_ref() {
            Some(m) if m.kind == MenuKind::Context && self.remote.is_none() => m.query.trim(),
            _ => return,
        };
        let read = searchable(query)
            .then(|| self.repo_pr_read(query.to_owned(), Some(SEARCH_DELAY), cx))
            .flatten();
        if let Some(menu) = self.composer.menu.as_mut() {
            menu._search = read;
        }
    }

    pub(in crate::workspace) fn load_menu_items(&mut self, kind: MenuKind, cx: &mut Context<Self>) {
        // Its files, threads and commands are on the other machine: nothing of this machine's is offered.
        if self.remote.is_some() {
            return self.load_remote_at_items(kind, cx);
        }
        let cwd = self.cwd.clone();
        let account = self.composer_account();
        let contexts = self.context_menu_items(kind);
        if kind == MenuKind::Files {
            self.list_codex_models(cx); // the menu reloads when they land
            self.list_cursor_models(cx);
            self.list_antigravity_models(cx);
        }
        let models = (kind == MenuKind::Files).then(|| self.mention_models());
        let side_commands = !self.is_side_chat();
        let task = cx.background_spawn(async move {
            match (kind, account) {
                // Its own check: only threads of the composer's account (none when unbound).
                (MenuKind::Context, _) => contexts(),
                (MenuKind::Files, _) => {
                    let mut at = composer_menu::at_items(models.unwrap_or_default(), &cwd);
                    at.extend(contexts());
                    at
                }
                // Unbound: no account dir to read, so nothing (never the parent's).
                (_, None) => Vec::new(),
                (MenuKind::Commands, Some(a)) => {
                    composer_menu::command_items(a.provider, &a.config_dir, &cwd, side_commands)
                }
                (MenuKind::Skills, Some(a)) => {
                    composer_menu::skill_items(a.provider, &a.config_dir)
                }
            }
        });
        cx.spawn(async move |this, cx| {
            let items = Arc::new(task.await);
            let _ = this.update(cx, |this, cx| {
                this.set_menu_items(kind, items, cx);
                if kind == MenuKind::Context {
                    this.load_repo_prs(cx); // after the threads, so they show at once
                    this.search_repo_prs(cx); // a query typed (or pasted) before they landed
                }
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_words_are_searched() {
        for q in ["old", "release-notes", "v1.2", "1234", "ünïcode"] {
            assert!(super::searchable(q), "{q}");
        }
        for q in [
            "",
            "[derive",
            "!/bin/sh",
            "include<x>",
            "a:b",
            "repo:evil/x",
        ] {
            assert!(!super::searchable(q), "{q}");
        }
    }
}
