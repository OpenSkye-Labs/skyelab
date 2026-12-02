//! Shift-Tab from the composer into a timeline whose controls aren't drawn (#190). A GPUI `list` paints only the rows in
//! view, and tab stops are registered at paint, so while a reply streams in taller than the view (no controls yet) the
//! replies above have no stops: Shift-Tab went past the whole timeline to the header. When it leaves the composer
//! stack that way while rows sit above the view, the list scrolls just far enough for the row above to draw (its own
//! API, which stops following its end as a reader's scroll does), the focus goes back, and Shift-Tab runs again on the
//! next frame. The kit's reveal then brings the control it lands on into view.

use crate::ui::window_root::TabPrev;
use crate::workspace::thread::ThreadView;
use gpui::{App, Context, FocusHandle, Window, px};

/// Rows climbed for one Shift-Tab before giving up (each is one frame): replies without a control are rare.
const MAX_STEPS: u8 = 4;

#[derive(Default)]
pub(in crate::workspace) struct Entry {
    /// Tracked by the composer stack, by the timeline's rows and by the list walk's entry stop, made on first use.
    focus: Option<(FocusHandle, FocusHandle, FocusHandle)>,
    /// Rows climbed so far by the Shift-Tab being replayed; 0 when the user pressed it.
    steps: u8,
}

impl Entry {
    /// The composer stack's handle, the rows' and the list walk's entry stop.
    pub(in crate::workspace) fn handles(
        &mut self,
        cx: &mut App,
    ) -> (FocusHandle, FocusHandle, FocusHandle) {
        self.focus
            .get_or_insert_with(|| {
                let entry = cx.focus_handle().tab_stop(true);
                (cx.focus_handle(), cx.focus_handle(), entry)
            })
            .clone()
    }
}

impl ThreadView {
    /// Runs before the window root moves the focus (it propagates there), and checks where it went after.
    pub(in crate::workspace) fn tab_prev_into_timeline(
        &mut self,
        _: &TabPrev,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.propagate();
        let replayed = std::mem::take(&mut self.timeline.entry.steps);
        let (stack, rows, _) = self.timeline.entry.handles(cx);
        if !stack.contains_focused(window, cx) {
            return;
        }
        let Some(from) = window.focused(cx) else {
            return;
        };
        let handle = window.window_handle();
        cx.defer_in(window, move |this, window, cx| {
            let left_back =
                !stack.contains_focused(window, cx) && !rows.contains_focused(window, cx);
            let list = this.lists.timeline(handle).list.clone();
            let top = list.logical_scroll_top();
            // Row 0 drawn means every row's stops were there to land on.
            if !left_back || replayed >= MAX_STEPS || top.item_ix == 0 {
                return;
            }
            // Up just past the top row's start: the row above draws, at the least motion.
            list.scroll_by(-(top.offset_in_item + px(1.)));
            list.scroll_to(list.logical_scroll_top());
            this.timeline.entry.steps = replayed + 1;
            window.focus(&from, cx);
            // Once the timeline has painted the row above, with its stops (the list walk's own trigger).
            crate::ui::replay_after_draw(window, true);
        });
    }
}
