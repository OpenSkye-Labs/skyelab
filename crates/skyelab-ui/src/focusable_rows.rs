//! A focus handle per row of a GPUI `list`, given to the list through `ListState::splice_focusable` (docs/gpui/keyboard.md,
//! "Focus model", rule 2). Once a row's handle contains the focus, GPUI keeps drawing that row after it scrolls out of
//! view, so a focused control in it keeps its focus, its ring and its accessibility node (#194). Each row's element
//! tracks [`FocusableRows::handle`]; the handle is never a tab stop.

use gpui::{App, FocusHandle, ListState, Window};
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

#[derive(Clone, Default)]
pub struct FocusableRows(Rc<RefCell<Vec<FocusHandle>>>);

impl FocusableRows {
    /// `list.reset(count)`, every row with a fresh handle.
    pub fn reset(&self, list: &ListState, count: usize, cx: &App) {
        list.reset(count);
        let handles: Vec<FocusHandle> = (0..count).map(|_| cx.focus_handle()).collect();
        list.splice_focusable(0..count, handles.iter().cloned().map(Some));
        *self.0.borrow_mut() = handles;
    }

    /// `list.splice(old, count)`: rows `old` were replaced by `count` rows, each with a handle. The first rows of the
    /// range keep theirs, so a row replaced by itself still holds a focus inside it. A row changed in place and only
    /// remeasured keeps its handle without a call here.
    pub fn splice(&self, list: &ListState, old: Range<usize>, count: usize, cx: &App) {
        let mut handles = self.0.borrow_mut();
        // Never out of step while every change to `list` comes through here; if one didn't, rows past the end get
        // fresh handles (they keep no focus until their next splice) rather than another row's.
        handles.resize_with(list.item_count(), || cx.focus_handle());
        let old = old.start.min(handles.len())..old.end.min(handles.len());
        let kept = old.len().min(count);
        let new: Vec<FocusHandle> = handles[old.start..old.start + kept]
            .iter()
            .cloned()
            .chain((kept..count).map(|_| cx.focus_handle()))
            .collect();
        list.splice_focusable(old.clone(), new.iter().cloned().map(Some));
        handles.splice(old, new);
    }

    /// The handle row `ix`'s element tracks.
    pub fn handle(&self, ix: usize) -> Option<FocusHandle> {
        self.0.borrow().get(ix).cloned()
    }

    /// The row holding the focus, if any.
    pub fn focused_row(&self, window: &Window, cx: &App) -> Option<usize> {
        self.0
            .borrow()
            .iter()
            .position(|h| h.contains_focused(window, cx))
    }
}

#[cfg(test)]
#[path = "focusable_rows_test.rs"]
mod tests;
