//! A focus handle per row of a GPUI `list`, given to the list through `ListState::splice_focusable` (docs/gpui/keyboard.md,
//! "Focus model", rule 2). Once a row's handle contains the focus, GPUI keeps drawing that row after it scrolls out of
//! view, so a focused control in it keeps its focus, its ring and its accessibility node (#194). Each row's element
//! tracks its handle through [`FocusableRows::wrap`]; the handle is never a tab stop. GPUI lays the kept row out after
//! the rows in view, which at the list's end is inside its bottom padding: `wrap` draws it far below instead, clipped,
//! so it isn't painted (or reported to Accessibility) at the end of the list (#221).

use gpui::{
    AnyElement, App, FocusHandle, InteractiveElement as _, IntoElement as _, ListState,
    ParentElement as _, Styled as _, Window, div, px,
};
use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;

/// How far below its place the kept row is drawn: past any list's bounds, so it is clipped out.
const KEPT_OFFSET: f32 = 100_000.;

#[derive(Clone, Default)]
pub struct FocusableRows {
    handles: Rc<RefCell<Vec<FocusHandle>>>,
    /// The focused row GPUI keeps drawing after the rows in view (`note_kept`).
    kept: Rc<Cell<Option<usize>>>,
}

impl FocusableRows {
    /// `list.reset(count)`, every row with a fresh handle.
    pub fn reset(&self, list: &ListState, count: usize, cx: &App) {
        list.reset(count);
        let handles: Vec<FocusHandle> = (0..count).map(|_| cx.focus_handle()).collect();
        list.splice_focusable(0..count, handles.iter().cloned().map(Some));
        *self.handles.borrow_mut() = handles;
    }

    /// `list.splice(old, count)`: rows `old` were replaced by `count` rows, each with a handle. The first rows of the
    /// range keep theirs, so a row replaced by itself still holds a focus inside it. A row changed in place and only
    /// remeasured keeps its handle without a call here.
    pub fn splice(&self, list: &ListState, old: Range<usize>, count: usize, cx: &App) {
        let mut handles = self.handles.borrow_mut();
        // Every change to `list` must come through here, or handles shift onto other rows; this only keeps the
        // indexing in bounds.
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
        self.handles.borrow().get(ix).cloned()
    }

    /// Notes the focused row when it is above the list's top: the one GPUI keeps drawing after the rows in view.
    /// Called from canvases before the list lays out and after it. Before, the top can still be a `scroll_to_end`
    /// anchor past the last row, so the last answer stands; after, it is where the list drew. Returns whether the
    /// answer changed, so a call after layout can ask for the frame that draws it.
    pub fn note_kept(&self, list: &ListState, window: &Window, cx: &App) -> bool {
        let top = list.logical_scroll_top().item_ix;
        if top >= list.item_count() {
            return false;
        }
        let kept = self.focused_row(window, cx).filter(|&ix| ix < top);
        self.kept.replace(kept) != kept
    }

    /// Row `ix`'s element, tracking its handle. The kept row (`note_kept`) is drawn far below its place, clipped out
    /// of the list: it keeps its focus, out of sight.
    pub fn wrap(&self, ix: usize, row: AnyElement) -> AnyElement {
        let Some(h) = self.handle(ix) else {
            return row;
        };
        let row = div().w_full().track_focus(&h).child(row);
        if self.kept.get() == Some(ix) {
            row.relative().top(px(KEPT_OFFSET)).into_any_element()
        } else {
            row.into_any_element()
        }
    }

    /// The row holding the focus, if any.
    pub fn focused_row(&self, window: &Window, cx: &App) -> Option<usize> {
        self.handles
            .borrow()
            .iter()
            .position(|h| h.contains_focused(window, cx))
    }
}

#[cfg(test)]
#[path = "focusable_rows_test.rs"]
mod tests;
