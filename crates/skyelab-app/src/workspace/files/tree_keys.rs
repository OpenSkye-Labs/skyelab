//! The Files tree's keys: Up/Down move, Right opens or steps in, Left closes or goes to the parent, and typed letters
//! jump to the next row whose name starts with them.

use super::super::tree_model::{self, RowKind};
use super::{Collapse, Expand, FileTreePanel, TYPE_PAUSE};
use gpui::{Context, KeyDownEvent, ScrollStrategy, Window};

impl FileTreePanel {
    pub(super) fn selected_ix(&self) -> Option<usize> {
        let sel = self.selected.as_ref()?;
        self.rows.iter().position(|r| &r.path == sel)
    }

    pub(super) fn select(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(row) = self.rows.get(ix) {
            self.selected = Some(row.path.clone());
            self.glide = None;
            self.scroll.scroll_to_item(ix, ScrollStrategy::Nearest);
            cx.notify();
        }
    }

    /// Moves by `step` rows, skipping note rows; from no selection, to the first row.
    pub(super) fn step(&mut self, step: isize, cx: &mut Context<Self>) {
        let mut ix = match self.selected_ix() {
            None => 0,
            Some(ix) => ix
                .saturating_add_signed(step)
                .min(self.rows.len().saturating_sub(1)),
        };
        while self
            .rows
            .get(ix)
            .is_some_and(|r| matches!(r.kind, RowKind::More(_)))
        {
            match ix.checked_add_signed(step) {
                Some(next) if next < self.rows.len() => ix = next,
                _ => return,
            }
        }
        self.select(ix, cx);
    }

    pub(super) fn expand(&mut self, _: &Expand, _: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.selected_ix() else { return };
        match self.rows[ix].kind {
            RowKind::Dir { open: false } => {
                let path = self.rows[ix].path.clone();
                self.toggle(&path, cx);
            }
            RowKind::Dir { open: true } => {
                let depth = self.rows[ix].depth;
                if self
                    .rows
                    .get(ix + 1)
                    .is_some_and(|r| r.depth > depth && !matches!(r.kind, RowKind::More(_)))
                {
                    self.select(ix + 1, cx);
                }
            }
            _ => {}
        }
    }

    pub(super) fn collapse(&mut self, _: &Collapse, _: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.selected_ix() else { return };
        let path = self.rows[ix].path.clone();
        if self.rows[ix].kind == (RowKind::Dir { open: true }) {
            self.toggle(&path, cx);
            return;
        }
        let parent = tree_model::parent(&path);
        if let Some(p) = self
            .rows
            .iter()
            .position(|r| r.path == parent && !matches!(r.kind, RowKind::More(_)))
        {
            self.select(p, cx);
        }
    }

    pub(super) fn on_key(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        let m = k.modifiers;
        if m.control || m.alt || m.platform || m.function {
            return;
        }
        let Some(ch) = k.key_char.as_deref().filter(|c| {
            let mut cs = c.chars();
            cs.next()
                .is_some_and(|c| !c.is_whitespace() && !c.is_control())
                && cs.next().is_none()
        }) else {
            return;
        };
        let now = cx.background_executor().now();
        let fresh = self
            .typed_at
            .is_none_or(|at| now.saturating_duration_since(at) > TYPE_PAUSE);
        if fresh {
            self.typed.clear();
        }
        self.typed.push_str(ch);
        self.typed_at = Some(now);
        cx.stop_propagation();
        if self.rows.is_empty() {
            return;
        }
        // A longer prefix may still match the selected row; a new one looks past it.
        let start = match self.selected_ix() {
            Some(ix) if fresh => ix + 1,
            Some(ix) => ix,
            None => 0,
        };
        if let Some(ix) = tree_model::find(&self.rows, start % self.rows.len(), &self.typed) {
            self.select(ix, cx);
        }
    }
}
