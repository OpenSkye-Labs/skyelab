//! The branch picker in the composer footer chip's popover (#142), and Enter in its search.

use super::BranchPicker;
use gpui::{Context, Window};

impl BranchPicker {
    /// Opens in the footer chip's popover (#142): the search focused, the details card left alone.
    pub fn open_anchored(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_open(true, cx);
        self.anchored = Some(window.window_handle());
        self.query.update(cx, |q, cx| q.focus(window, cx));
    }

    /// The popover closed by itself (Escape, a press outside): nothing left to close.
    pub fn popover_closed(&mut self, cx: &mut Context<Self>) {
        if self.anchored.take().is_some() {
            self.set_open(false, cx);
        }
    }

    /// Enter in the search: creates the typed branch when no branch matches it.
    pub(super) fn enter(&mut self, cx: &mut Context<Self>) {
        let typed = self.query.read(cx).value().trim().to_owned();
        if self.creates(&typed, cx) {
            self.create(typed, cx);
        }
    }

    /// Whether `typed` names a branch to create: not empty, matching no branch, on a picker that switches.
    pub(super) fn creates(&self, typed: &str, cx: &gpui::App) -> bool {
        let needle = typed.to_lowercase();
        !typed.is_empty()
            && !self.picks_base(cx)
            && !self
                .branches
                .local
                .iter()
                .any(|b| b.to_lowercase().contains(&needle))
    }
}
