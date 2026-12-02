//! The Changes panel from the keyboard (#231; docs/gpui/keyboard.md, "Focus model"). The Changed files tree and the
//! diff are one Tab stop each: one focus handle per list, carried by its cursor row. In the tree Up and Down move,
//! Left folds a folder (or goes to a file's folder), Right opens one, Return or Space does what a click does. In the
//! diff Up and Down move between lines' "Comment on line N" buttons and Return or Space opens a comment there. A cursor
//! row that scrolled out of view hands the cursor to the first row drawn, so the stop is always on screen and a
//! focus never sits on a row nothing draws.

use super::ChangesView;
use crate::workspace::changes_model::{LineKind, Row};
use crate::workspace::changes_tree::TreeRow;
use gpui::{App, Context, FocusHandle, IntoElement as _, KeyBinding, Styled as _, Window, actions};
use std::ops::Range;
use std::path::PathBuf;

actions!(
    changes_keys,
    [NextRow, PrevRow, OpenRow, FoldRow, UnfoldRow]
);

pub(super) const TREE_CONTEXT: &str = "ChangesTree";
pub(super) const DIFF_CONTEXT: &str = "ChangesDiff";

pub(super) fn bind_keys(cx: &mut App) {
    let mut keys = Vec::new();
    for ctx in [TREE_CONTEXT, DIFF_CONTEXT] {
        keys.extend([
            KeyBinding::new("down", NextRow, Some(ctx)),
            KeyBinding::new("up", PrevRow, Some(ctx)),
            KeyBinding::new("enter", OpenRow, Some(ctx)),
            KeyBinding::new("space", OpenRow, Some(ctx)),
        ]);
    }
    keys.push(KeyBinding::new("left", FoldRow, Some(TREE_CONTEXT)));
    keys.push(KeyBinding::new("right", UnfoldRow, Some(TREE_CONTEXT)));
    cx.bind_keys(keys);
}

/// Where each list's Tab stop sits.
pub(super) struct RowKeys {
    pub(super) tree: FocusHandle,
    pub(super) diff: FocusHandle,
    /// The tree's cursor row, by path (it survives a reload and a fold).
    tree_cursor: Option<PathBuf>,
    /// The diff's cursor: a unified row holding a line.
    pub(super) diff_cursor: Option<usize>,
    /// The tree rows last drawn (`uniform_list` first draws one row alone to measure it, then the visible ones).
    tree_drawn: Range<usize>,
}

impl RowKeys {
    pub(super) fn new(cx: &App) -> Self {
        Self {
            tree: cx.focus_handle(),
            diff: cx.focus_handle(),
            tree_cursor: None,
            diff_cursor: None,
            tree_drawn: 0..0,
        }
    }
}

fn is_line(rows: &[Row], ix: usize) -> bool {
    matches!(rows.get(ix), Some(Row::Line { .. }))
}

impl ChangesView {
    fn tree_key(&self, ix: usize) -> Option<PathBuf> {
        match self.tree.get(ix)? {
            TreeRow::Dir { path, .. } => Some(path.clone()),
            TreeRow::File { ix, .. } => Some(self.changes.as_ref()?.files.get(*ix)?.path.clone()),
        }
    }

    /// The tree's cursor row: the cursor's, else the shown file's, else the first.
    pub(super) fn tree_cursor_ix(&self) -> Option<usize> {
        let at = |path: &PathBuf| {
            (0..self.tree.len()).find(|&ix| self.tree_key(ix).as_ref() == Some(path))
        };
        let cursor = self.keys.tree_cursor.as_ref().and_then(at);
        cursor
            .or_else(|| self.active_file.as_ref().and_then(at))
            .or_else(|| (!self.tree.is_empty()).then_some(0))
    }

    /// The row carrying the tree's Tab stop: the cursor's while drawn, else the first row drawn.
    fn tree_at(&self) -> Option<usize> {
        let drawn = &self.keys.tree_drawn;
        let cursor = self.tree_cursor_ix();
        match drawn.is_empty() {
            true => cursor,
            false => cursor.filter(|ix| drawn.contains(ix)).or(Some(drawn.start)),
        }
        // The rows last drawn can outlive a reload or a fold until the next frame.
        .filter(|&ix| ix < self.tree.len())
    }

    /// While the tree draws rows `drawn`: the row carrying its Tab stop.
    pub(super) fn tree_stop(&mut self, drawn: &Range<usize>) -> Option<usize> {
        self.keys.tree_drawn = drawn.clone();
        self.tree_at()
    }

    /// The diff row holding the Tab stop: the cursor's while it is drawn, else the first line drawn.
    pub(super) fn diff_cursor_row(&self) -> Option<usize> {
        let rows = &self.changes.as_ref()?.rows;
        let shown = |row: usize| {
            let view = self.list.viewport_bounds();
            self.list
                .bounds_for_item(self.item_of(row))
                .is_none_or(|b| b.intersects(&view))
        };
        self.keys
            .diff_cursor
            .filter(|&r| is_line(rows, r) && shown(r))
            .or_else(|| (self.top_row()..rows.len()).find(|&r| is_line(rows, r)))
    }

    /// The list item showing unified row `row`, in either layout.
    fn item_of(&self, row: usize) -> usize {
        if self.prefs.split {
            self.split.iter().position(|s| s.shows(row)).unwrap_or(0)
        } else {
            row
        }
    }

    /// Whether the gutter of unified row `row` on the `left` half (unified rows draw theirs as the right) carries the
    /// diff's stop: the cursor's row, on the half a split layout shows it (a removed line's on the left).
    /// The focused diff line's ring, over its whole row: drawn last in the row, it takes no clicks.
    pub(super) fn diff_ring(
        &self,
        shown: &[usize],
        window: &Window,
        cx: &App,
    ) -> Option<gpui::AnyElement> {
        let at = shown.iter().any(|&i| self.keys.diff_cursor == Some(i));
        let focused = at && self.commentable() && self.keys.diff.is_focused(window);
        let ring = crate::ui::ActiveTheme::theme(cx).ring;
        focused.then(|| {
            crate::ui::keyboard_ring::ring(
                gpui::div().absolute().inset_0(),
                true,
                window,
                move |r| r.border_1().border_color(ring),
            )
            .into_any_element()
        })
    }

    pub(super) fn gutter_has_stop(&self, row: usize, left: bool) -> bool {
        let removed = matches!(
            self.changes.as_ref().and_then(|c| c.rows.get(row)),
            Some(Row::Line {
                kind: LineKind::Removed,
                ..
            })
        );
        // The cursor `render` settled: the list's own state is borrowed while it lays out its rows.
        self.keys.diff_cursor == Some(row) && (!self.prefs.split || left == removed)
    }

    pub(super) fn next_row(&mut self, _: &NextRow, window: &mut Window, cx: &mut Context<Self>) {
        self.step(false, window, cx);
    }

    pub(super) fn prev_row(&mut self, _: &PrevRow, window: &mut Window, cx: &mut Context<Self>) {
        self.step(true, window, cx);
    }

    fn step(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.keys.tree.is_focused(window) {
            let Some(at) = self.tree_at() else { return };
            let to = if back {
                at.checked_sub(1)
            } else {
                Some(at + 1).filter(|&i| i < self.tree.len())
            };
            if let Some(to) = to {
                self.keys.tree_cursor = self.tree_key(to);
                self.fit
                    .files
                    .scroll_to_item(to, gpui::ScrollStrategy::Nearest);
            }
        } else if self.keys.diff.is_focused(window) {
            let (Some(at), Some(rows)) = (
                self.diff_cursor_row(),
                self.changes.as_ref().map(|c| &c.rows),
            ) else {
                return;
            };
            let to = match back {
                true => (0..at).rev().find(|&r| is_line(rows, r)),
                false => (at + 1..rows.len()).find(|&r| is_line(rows, r)),
            };
            if let Some(to) = to {
                self.keys.diff_cursor = Some(to);
                self.list.scroll_to_reveal_item(self.item_of(to));
            }
        } else {
            return cx.propagate();
        }
        cx.notify();
    }

    /// Return or Space: what a click on the cursor row does.
    pub(super) fn open_row(&mut self, _: &OpenRow, window: &mut Window, cx: &mut Context<Self>) {
        if self.keys.diff.is_focused(window) {
            if let Some(row) = self.diff_cursor_row() {
                self.open_draft(row, row, window, cx);
            }
            return;
        }
        let Some(ix) = self.tree_at().filter(|_| self.keys.tree.is_focused(window)) else {
            return cx.propagate();
        };
        match &self.tree[ix] {
            TreeRow::Dir { path, .. } => self.toggle_folder(&path.clone(), cx),
            TreeRow::File { ix, .. } => {
                let Some(f) = self.changes.as_ref().and_then(|c| c.files.get(*ix)) else {
                    return;
                };
                let (row, path) = (f.first_row, f.path.clone());
                self.scroll_to_row(row);
                self.active_file = Some(path);
                cx.notify();
            }
        }
    }

    /// Left: folds an open folder, else moves to the row's folder.
    pub(super) fn fold_row(&mut self, _: &FoldRow, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.tree_at().filter(|_| self.keys.tree.is_focused(window)) else {
            return cx.propagate();
        };
        let depth = |r: &TreeRow| match r {
            TreeRow::Dir { depth, .. } | TreeRow::File { depth, .. } => *depth,
        };
        match &self.tree[ix] {
            TreeRow::Dir {
                path, open: true, ..
            } => self.toggle_folder(&path.clone(), cx),
            row => {
                let d = depth(row);
                if let Some(up) = (0..ix).rev().find(|&i| depth(&self.tree[i]) < d) {
                    self.keys.tree_cursor = self.tree_key(up);
                    self.fit
                        .files
                        .scroll_to_item(up, gpui::ScrollStrategy::Nearest);
                    cx.notify();
                }
            }
        }
    }

    /// Right: opens a folded folder.
    pub(super) fn unfold_row(
        &mut self,
        _: &UnfoldRow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ix) = self.tree_at().filter(|_| self.keys.tree.is_focused(window)) else {
            return cx.propagate();
        };
        if let TreeRow::Dir {
            path, open: false, ..
        } = &self.tree[ix]
        {
            self.toggle_folder(&path.clone(), cx);
        }
    }
}
