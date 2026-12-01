//! The Files tab's filter: the folder's files (the picker's list, read off the UI thread, never by listing folders)
//! matched off the UI thread by every term of the query, at most `MAX_ENTRIES`, shown as a tree of their own with
//! the real hits' folders open (a folder matched by its own name stays closed over its files, #127). Clearing it brings back the folder's tree as it was.

use super::super::picker::list_files;
use super::super::tree_model::{self, Tree};
use super::{FileTreePanel, MAX_ENTRIES};
use crate::ui::{TextInput, TextInputEvent};
use gpui::{AppContext as _, Context, Entity, Subscription, Task, Window};
use skyelab_core::files::EntryKind;
use std::path::Path;
use std::sync::Arc;

pub(super) struct Filter {
    pub(super) input: Entity<TextInput>,
    pub(super) query: String,
    /// The folder's file list, read on the first filter and again after every change on disk or Refresh.
    files: Option<Arc<Vec<String>>>,
    /// The matches as a tree; `None` while no filter is set (or its first match hasn't landed).
    pub(super) tree: Option<Tree>,
    /// The query changed from code (a reveal cleared it): the field shows it on the next draw.
    pub(super) sync_field: bool,
    _task: Option<Task<()>>,
    _input: Subscription,
}

impl Filter {
    pub(super) fn new(window: &mut Window, cx: &mut Context<FileTreePanel>) -> Self {
        let input = cx.new(|cx| TextInput::new(window, cx).placeholder("Filter files"));
        let _input = cx.subscribe(&input, |this, input, e: &TextInputEvent, cx| {
            if matches!(e, TextInputEvent::Change) {
                let query = input.read(cx).value().to_string();
                this.set_filter(&query, cx);
            }
        });
        Self {
            input,
            query: String::new(),
            files: None,
            tree: None,
            sync_field: false,
            _task: None,
            _input,
        }
    }

    /// Another folder: no filter, no list.
    pub(super) fn reset(&mut self) {
        self.sync_field |= !self.query.is_empty();
        self.query.clear();
        (self.files, self.tree, self._task) = (None, None, None);
    }
}

#[cfg(test)]
thread_local! {
    static ON_MAIN: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// Whether the last match ran as a UI-thread task: the tests' proof that it doesn't (GPUI's test scheduler runs
/// background tasks on the test's own thread, so a thread id can't tell).
#[cfg(test)]
pub(in crate::workspace) fn filter_ran_on_main() -> Option<bool> {
    ON_MAIN.with(|m| m.get())
}

/// Matches the list in the background, first `MAX_ENTRIES` files still on disk (git lists a tracked file it lost),
/// `true` when more matched. Links are told apart by their own entry, never through a link.
fn matches(root: &Path, files: &[String], query: &str) -> (Vec<(String, EntryKind)>, bool) {
    let (hits, _) = tree_model::filter_paths(files, query, files.len());
    let mut out = Vec::new();
    for (p, listed) in hits {
        let full = p.split('/').fold(root.to_path_buf(), |at, c| at.join(c));
        let Ok(meta) = std::fs::symlink_metadata(full) else {
            continue;
        };
        if out.len() == MAX_ENTRIES {
            return (out, true);
        }
        let kind = if meta.file_type().is_symlink() {
            EntryKind::Link
        } else if listed == EntryKind::Dir && meta.is_dir() {
            EntryKind::Dir
        } else {
            EntryKind::File
        };
        out.push((p, kind));
    }
    (out, false)
}

impl FileTreePanel {
    /// Narrows the tree to the files whose path holds every term of `query`; `""` shows the whole tree again.
    pub fn set_filter(&mut self, query: &str, cx: &mut Context<Self>) {
        let query = query.trim().to_owned();
        if query == self.filter.query && (query.is_empty() || self.filter._task.is_some()) {
            return;
        }
        if query != self.filter.input.read(cx).value().trim() {
            self.filter.sync_field = true;
        }
        self.filter.query = query;
        if self.filter.query.is_empty() {
            (self.filter.tree, self.filter._task) = (None, None);
            self.expanded_all = false; // an Expand all under the filter opened only its folders
            self.rebuild();
            self.try_reveal(cx);
            cx.notify();
            return;
        }
        self.run_filter(false, cx);
    }

    /// The folder changed: a set filter matches again against a fresh list.
    pub(super) fn refilter(&mut self, cx: &mut Context<Self>) {
        self.filter.files = None;
        if !self.filter.query.is_empty() {
            self.run_filter(true, cx);
        }
    }

    /// `keep_open`: the same query again (the folder changed), so folders opened under it stay open.
    fn run_filter(&mut self, keep_open: bool, cx: &mut Context<Self>) {
        let (root, generation) = (self.root.clone(), self.generation);
        let (query, files) = (self.filter.query.clone(), self.filter.files.clone());
        #[cfg(test)]
        let executor = cx.background_executor().clone();
        let found = cx.background_spawn(async move {
            #[cfg(test)]
            ON_MAIN.with(|m| m.set(Some(executor.is_main_thread())));
            let files = files.unwrap_or_else(|| Arc::new(list_files(&root)));
            let (hits, cut) = matches(&root, &files, &query);
            let paths: Vec<String> = hits.iter().map(|(p, _)| p.clone()).collect();
            let open = tree_model::filter_open(&paths, &tree_model::terms(&query));
            (files, hits, cut, open)
        });
        let asked = self.filter.query.clone();
        // A newer query (or reset) drops this one.
        self.filter._task = Some(cx.spawn(async move |this, cx| {
            let (files, hits, cut, open) = found.await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation || this.filter.query != asked {
                    return;
                }
                this.filter.files = Some(files);
                let mut tree = tree_model::filtered(&hits);
                tree.open = open;
                if let Some(shown) = this.filter.tree.as_ref().filter(|_| keep_open) {
                    let still = shown.open.iter().filter(|d| tree.has_dir(d));
                    tree.open.extend(still.cloned().collect::<Vec<_>>());
                }
                if let Some(root) = tree.loaded.get_mut("") {
                    root.truncated = cut;
                }
                this.filter.tree = Some(tree);
                this.rebuild();
                this.read_shown(cx); // folders the user opened under it list again
                cx.notify();
            });
        }));
    }

    /// Shows a query changed from code in the field (needs the window, so it waits for a draw).
    pub(super) fn sync_filter_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.filter.sync_field) {
            let query = self.filter.query.clone();
            self.filter
                .input
                .update(cx, |i, cx| i.set_value(query, window, cx));
        }
    }
}
