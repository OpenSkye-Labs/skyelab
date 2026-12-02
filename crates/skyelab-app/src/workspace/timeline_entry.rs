//! Shift-Tab from the composer into a timeline whose controls aren't drawn (#190). A GPUI `list` paints only the rows in
//! view, and tab stops are registered at paint, so while a reply streams in taller than the view (no controls yet) the
//! replies above have no stops: Shift-Tab went past the whole timeline to the header. When it leaves the composer
//! stack that way while rows sit above the view, the list scrolls just far enough for the row above to draw (its own
//! API, which stops following its end as a reader's scroll does), the focus goes back, and Shift-Tab runs again on the
//! next frame. The kit's reveal then brings the control it lands on into view. With rows below the view instead
//! (scrolled up), the list goes to its end first, so Shift-Tab starts at the last row as it does at the end (#220).

use crate::ui::window_root::TabPrev;
use crate::workspace::thread::ThreadView;
use gpui::{App, Context, FocusHandle, Window, px};

/// Rows climbed for one Shift-Tab before giving up (each is one frame): replies without a control are rare.
const MAX_STEPS: u8 = 4;
/// The most a climb back from the end may take on its way to the reader's row (`Entry::floor`).
const MAX_CLIMB: u8 = 32;

#[derive(Default)]
pub(in crate::workspace) struct Entry {
    /// Tracked by the composer stack, by the timeline's rows and by the list walk's entry stop, made on first use.
    focus: Option<(FocusHandle, FocusHandle, FocusHandle)>,
    /// Rows climbed so far by the Shift-Tab being replayed; 0 when the user pressed it.
    steps: u8,
    /// Set by the jump to the end (#220): the top row the reader was at. The climb back from the end goes on past
    /// `MAX_STEPS` until it reaches it, as rows below the reader can have no control.
    floor: Option<usize>,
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
        let floor = self.timeline.entry.floor.take();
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
            // Rows below the view (scrolled up, #220): the first stop back from the composer is the last row's last
            // control, so the list goes to its end and the press runs again; the pill or the last row drawn isn't it.
            // Away from the end: the last row can sit under the composer, inside the list's bounds, with the pill shown.
            let away = !this.lists.timeline(handle).following();
            let last = list.item_count().saturating_sub(1);
            let below = list
                .bounds_for_item(last)
                .is_none_or(|b| b.bottom() > list.viewport_bounds().bottom() + px(0.5));
            if replayed == 0
                && list.item_count() > 0
                && (below || away)
                && !stack.contains_focused(window, cx)
            {
                this.timeline.entry.floor = Some(list.logical_scroll_top().item_ix);
                list.scroll_to_end();
                this.timeline.entry.steps = 1;
                window.focus(&from, cx);
                crate::ui::replay_after_draw(window, true);
                return;
            }
            let top = list.logical_scroll_top();
            // Row 0 drawn means every row's stops were there to land on; past the reader's row they were drawn too.
            let capped = replayed >= MAX_CLIMB
                || (replayed >= MAX_STEPS && floor.is_none_or(|f| top.item_ix <= f));
            if !left_back || capped || top.item_ix == 0 {
                return;
            }
            // Up just past the top row's start: the row above draws, at the least motion.
            list.scroll_by(-(top.offset_in_item + px(1.)));
            list.scroll_to(list.logical_scroll_top());
            this.timeline.entry.steps = replayed.saturating_add(1);
            this.timeline.entry.floor = floor;
            window.focus(&from, cx);
            // Once the timeline has painted the row above, with its stops (the list walk's own trigger).
            crate::ui::replay_after_draw(window, true);
        });
    }
}
