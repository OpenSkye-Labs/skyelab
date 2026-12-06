//! The thread list is one roving Tab stop (docs/gpui/keyboard.md, "Focus model"; #208): Tab, or Down from the search
//! field, enters on the row last focused, else the shown thread's; Up and Down move between rows, Return opens one,
//! and the menu key or Shift-F10 opens its menu. With no row focused (a section button), these keys go on to it. Every row tracks its own focus handle, kept by key across rebuilds and given to
//! the list through `splice_focusable`, so a focused row stays drawn when it scrolls out.

use super::*;
use gpui::{AnyElement, Div, FocusHandle, KeyBinding, Stateful, actions};
use std::collections::HashMap;

actions!(sidebar, [NextRow, PrevRow, OpenRow, OpenRowMenu]);

pub(in crate::workspace) const LIST_CONTEXT: &str = "SidebarList";
pub(in crate::workspace) const SEARCH_CONTEXT: &str = "SidebarSearch";

pub(in crate::workspace) fn bind_keys(cx: &mut App) {
    let list = Some(LIST_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("down", NextRow, list),
        KeyBinding::new("up", PrevRow, list),
        KeyBinding::new("enter", OpenRow, list),
        KeyBinding::new("shift-f10", OpenRowMenu, list),
        KeyBinding::new("menu", OpenRowMenu, list),
        KeyBinding::new("down", NextRow, Some(SEARCH_CONTEXT)),
    ]);
}

pub(in crate::workspace) struct RowFocus {
    handles: HashMap<SharedString, FocusHandle>,
    /// Each list entry's key, `None` for one that takes no focus (a plain header, an empty state).
    keys: Vec<Option<SharedString>>,
    /// The roving position: the row that last held the focus. Tab enters there.
    cursor: Option<SharedString>,
    /// A Tab stop at the list's top, used while the current row isn't drawn: it hands the focus to that row.
    pub(super) entry: FocusHandle,
}

impl RowFocus {
    pub(super) fn new(cx: &App) -> Self {
        Self {
            handles: HashMap::new(),
            keys: Vec::new(),
            cursor: None,
            entry: cx.focus_handle(),
        }
    }
}

impl Sidebar {
    /// Gives every focusable entry its handle (kept by key), after `list.reset`.
    pub(super) fn focus_rows(&mut self, cx: &App) {
        let mut seen = std::collections::HashSet::new();
        let keys: Vec<Option<SharedString>> = (0..self.entries.len())
            .map(|ix| self.entry_key(ix).filter(|k| seen.insert(k.clone())))
            .collect();
        // The pinned entries aren't the list's: their rows track their own handles.
        let listed = self.pinned_at();
        let f = &mut self.rows_focus;
        f.handles.retain(|k, _| seen.contains(k));
        let handles: Vec<Option<FocusHandle>> = keys
            .iter()
            .map(|k| {
                k.as_ref().map(|k| {
                    f.handles
                        .entry(k.clone())
                        .or_insert_with(|| cx.focus_handle())
                        .clone()
                })
            })
            .collect();
        self.list
            .splice_focusable(0..listed, handles.into_iter().take(listed));
        f.keys = keys;
    }

    fn entry_key(&self, ix: usize) -> Option<SharedString> {
        match self.entries[ix] {
            Entry::Header(s) if self.sections[s].foldable => {
                Some(format!("fold:{}", self.sections[s].title).into())
            }
            Entry::ShelfHead(k) => Some(format!("fold:{}", self.shelves[k].title).into()),
            Entry::ShelfMore(k) => Some(format!("more:{k}").into()),
            Entry::ArchivedHead => Some("archived".into()),
            _ => self.entry_item(ix).map(|i| i.id.clone()),
        }
    }

    fn entry_item(&self, ix: usize) -> Option<&SidebarItem> {
        match self.entries[ix] {
            Entry::Row(s, i) => Some(&self.sections[s].items[i]),
            Entry::ShelfRow(k, i) => Some(&self.shelves[k].items[i]),
            Entry::Archived(i) => self.archived.as_ref().map(|a| &a.items[i]),
            _ => None,
        }
    }

    #[cfg(all(test, unix))]
    pub(in crate::workspace) fn label_at(&self, ix: usize) -> Option<SharedString> {
        self.entry_item(ix).map(|i| i.label.clone())
    }

    fn handle_at(&self, ix: usize) -> Option<&FocusHandle> {
        let key = self.rows_focus.keys.get(ix)?.as_ref()?;
        self.rows_focus.handles.get(key)
    }

    fn focused_ix(&self, window: &Window) -> Option<usize> {
        (0..self.rows_focus.keys.len())
            .find(|&ix| self.handle_at(ix).is_some_and(|h| h.is_focused(window)))
    }

    /// The row Tab enters on: the roving position while its row is listed, else the shown thread's row, else the
    /// first.
    fn cursor_ix(&self) -> Option<usize> {
        let keys = &self.rows_focus.keys;
        let cursor = self.rows_focus.cursor.as_ref();
        cursor
            .and_then(|c| keys.iter().position(|k| k.as_ref() == Some(c)))
            .or_else(|| {
                (0..self.entries.len()).find(|&ix| {
                    keys.get(ix).is_some_and(Option::is_some)
                        && self.entry_item(ix).is_some_and(|i| i.selected)
                })
            })
            .or_else(|| keys.iter().position(Option::is_some))
    }

    /// Before a frame: a focused row becomes the roving position.
    pub(super) fn settle_cursor(&mut self, window: &Window) {
        if let Some(ix) = self.focused_ix(window) {
            self.rows_focus.cursor = self.rows_focus.keys[ix].clone();
        }
    }

    /// Entry `ix`'s handle, a Tab stop when it is the current row.
    pub(in crate::workspace) fn row_focus(&self, ix: usize) -> Option<FocusHandle> {
        let h = self.handle_at(ix)?.clone();
        Some(h.tab_stop(self.cursor_ix() == Some(ix)))
    }

    /// Whether the list's own stop stands in for the current row: that row wasn't drawn in view last frame.
    pub(super) fn entry_stop(&self) -> bool {
        let view = self.list.viewport_bounds();
        self.cursor_ix().is_some_and(|ix| {
            // A pinned entry is always drawn.
            ix < self.pinned_at()
                && self
                    .list
                    .bounds_for_item(ix)
                    .is_none_or(|b| !b.intersects(&view))
        })
    }

    pub(super) fn enter_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(ix) = self.cursor_ix() {
            self.focus_entry(ix, window, cx);
        }
    }

    fn focus_entry(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(h) = self.handle_at(ix).cloned() else {
            return;
        };
        self.rows_focus.cursor = self.rows_focus.keys[ix].clone();
        if ix < self.pinned_at() {
            self.list.scroll_to_reveal_item(ix);
        }
        window.focus(&h, cx);
        cx.notify();
    }

    fn step(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        let from = self.focused_ix(window);
        let from_search = self.search.read(cx).focus_handle(cx).is_focused(window);
        if from.is_none() && (back || !from_search) {
            return cx.propagate();
        }
        let keys = &self.rows_focus.keys;
        let next = match (from, back) {
            (Some(i), false) => (i + 1..keys.len()).find(|&j| keys[j].is_some()),
            (Some(i), true) => (0..i).rev().find(|&j| keys[j].is_some()),
            (None, _) => self.cursor_ix(),
        };
        match next {
            Some(ix) => self.focus_entry(ix, window, cx),
            None if back && from.is_some() && self.searchable => {
                window.focus(&self.search.read(cx).focus_handle(cx), cx)
            }
            None => {}
        }
    }

    pub(super) fn next_row(&mut self, _: &NextRow, window: &mut Window, cx: &mut Context<Self>) {
        self.step(false, window, cx);
    }

    pub(super) fn prev_row(&mut self, _: &PrevRow, window: &mut Window, cx: &mut Context<Self>) {
        self.step(true, window, cx);
    }

    /// Return: what a click on the focused entry does.
    pub(super) fn open_row(&mut self, _: &OpenRow, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.focused_ix(window) else {
            return cx.propagate();
        };
        if let Some(item) = self.entry_item(ix) {
            return dispatch(item.action.boxed_clone(), window, cx);
        }
        match self.entries[ix] {
            Entry::Header(s) => self.toggle(&self.sections[s].title.clone(), cx),
            Entry::ShelfHead(k) => self.toggle(&self.shelves[k].title.clone(), cx),
            Entry::ShelfMore(_) => self.show_more(cx),
            Entry::ArchivedHead => {
                if let Some(a) = &self.archived {
                    dispatch(a.toggle.boxed_clone(), window, cx)
                }
            }
            _ => {}
        }
    }

    /// The menu key or Shift-F10: the focused row's menu, at its bottom left.
    pub(super) fn open_focused_menu(
        &mut self,
        _: &OpenRowMenu,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ix) = self.focused_ix(window) else {
            return cx.propagate();
        };
        let Some(marks) = self.entry_item(ix).and_then(|i| self.marks.get(&i.id)) else {
            return;
        };
        if marks.menu.is_empty() && marks.shelf.is_none() {
            return;
        }
        let entries = marks
            .menu
            .iter()
            .map(|(l, a)| (l.clone(), a.boxed_clone()))
            .collect();
        let shelf = marks.shelf.clone();
        let delete = marks.delete.as_ref().map(|a| a.boxed_clone());
        // A pinned row (under the list) isn't one of the list's: its menu opens at the list's bottom edge, just above it.
        let at = self.list.bounds_for_item(ix).map_or_else(
            || match ix < self.pinned_at() {
                true => self.list.viewport_bounds().origin,
                false => {
                    self.list.viewport_bounds().bottom_left()
                        + gpui::point(gpui::px(16.), gpui::px(0.))
                }
            },
            |b| gpui::point(b.left() + gpui::px(16.), b.bottom()),
        );
        self.open_row_menu(entries, shelf, delete, at, window, cx);
    }
}

/// A row or toggle that takes the focus: `focus` tracked, its ring drawn while the keyboard moved it there.
pub(in crate::workspace) fn focusable(
    row: Stateful<Div>,
    focus: Option<FocusHandle>,
    window: &Window,
    ring: gpui::Hsla,
) -> AnyElement {
    let focused = focus.as_ref().is_some_and(|h| h.is_focused(window));
    let row =
        ui::keyboard_ring::ring(row, focused, window, move |r| r.border_color(ring)).test_support();
    match focus {
        Some(h) => ui::focus_scroll::track_focused(focused, row.track_focus(&h)).into_any_element(),
        None => row.into_any_element(),
    }
}
