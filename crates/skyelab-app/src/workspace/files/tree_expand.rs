//! The Files tree's Expand all / Collapse all, and revealing a file: its folders opened as they are read, its row
//! selected and glided to.

use super::super::tree_model::{self, RowKind};
use super::{FileTreePanel, Glide, MAX_EXPAND};
use gpui::Context;

impl FileTreePanel {
    /// Opens every folder, as each is read: never one cut at the cap, never more than [`MAX_EXPAND`].
    pub fn expand_all(&mut self, cx: &mut Context<Self>) {
        self.expanded_all = true;
        if let Some(tree) = self.filter.tree.as_mut() {
            let dirs: Vec<String> = tree
                .loaded
                .keys()
                .filter(|d| !d.is_empty())
                .cloned()
                .collect();
            tree.open.extend(dirs);
        } else {
            self.expanding = true;
            self.skip.clear();
            return self.flush(cx);
        }
        self.rebuild();
        cx.notify();
    }

    /// Opens the closed folders on screen; `false` when there were none to open.
    pub(super) fn open_more(&mut self, cx: &mut Context<Self>) -> bool {
        let now = cx.background_executor().now();
        let mut opened = false;
        for row in self.tree.rows() {
            if self.tree.open.len() >= MAX_EXPAND {
                self.expanding = false;
                break;
            }
            let cut = self.tree.loaded.get(&row.path).is_some_and(|l| l.truncated);
            if row.kind == (RowKind::Dir { open: false }) && !cut && !self.skip.contains(&row.path)
            {
                self.appeared.insert(row.path.clone(), now);
                self.tree.open.insert(row.path);
                opened = true;
            }
        }
        opened
    }

    pub fn collapse_all(&mut self, cx: &mut Context<Self>) {
        (self.expanding, self.expanded_all) = (false, false);
        self.active_mut().open.clear();
        self.rebuild();
        cx.notify();
    }

    /// Selects `path` (`/`-separated, relative to the root) and glides to it, opening the folders on its way as they
    /// are read. A filter that hides it is cleared. A path the tree can't list (ignored, past a folder's cap) is
    /// dropped as soon as the folder that should hold it is listed without it.
    pub fn reveal(&mut self, path: &str, cx: &mut Context<Self>) {
        if self.filter.tree.is_some() {
            if let Some(ix) = self.rows.iter().position(|r| r.path == path) {
                return self.glide_to(ix, cx);
            }
            self.set_filter("", cx);
        }
        self.pending_reveal = Some(path.to_owned());
        self.try_reveal(cx);
    }

    /// Takes the next step of a pending reveal: opens a listed folder on the way, selects the row once it shows.
    pub(super) fn try_reveal(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.pending_reveal.clone() else {
            return;
        };
        if self.filter.tree.is_some() {
            return;
        }
        let mut changed = false;
        let mut chain = tree_model::ancestors(&path);
        chain.push(path.clone());
        for (i, step) in chain.iter().enumerate() {
            let parent = tree_model::parent(step);
            let Some(listing) = self.tree.loaded.get(parent) else {
                break; // not read yet: the next landing goes on
            };
            let name = step.rsplit('/').next().unwrap_or(step);
            let kind = listing
                .entries
                .iter()
                .find(|e| e.name == name)
                .map(|e| e.kind);
            let last = i + 1 == chain.len();
            match kind {
                Some(_) if last => {
                    self.pending_reveal = None;
                    if changed {
                        self.rebuild();
                    }
                    if let Some(ix) = self.rows.iter().position(|r| &r.path == step) {
                        self.glide_to(ix, cx);
                    }
                    return;
                }
                Some(skyelab_core::files::EntryKind::Dir) => {
                    changed |= self.tree.open.insert(step.clone());
                }
                // Not listed (ignored, cut, gone), or a link or file on the way: the tree can't open it.
                _ => {
                    self.pending_reveal = None;
                    break;
                }
            }
        }
        if changed {
            self.rebuild();
            self.read_shown(cx);
            cx.notify();
        }
    }

    /// Selects row `ix` and starts the glide to it (`step_glide` draws it, at once under Reduce Motion).
    pub(super) fn glide_to(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(row) = self.rows.get(ix) {
            self.selected = Some(row.path.clone());
            self.glide = Some(Glide { to: ix, from: None });
            cx.notify();
        }
    }
}
