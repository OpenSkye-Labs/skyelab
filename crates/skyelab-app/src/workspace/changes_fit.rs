//! How the Changes tab fits its width (#201): the file list beside the diff, or above it below [`STACK_BELOW`], where
//! a 160 px column would cut every name to a letter or two. Stacked, the list spans the tab, scrolls in at most a
//! third of its height and keeps the file last jumped to in view; its ticks and rows are the same either way.

use super::{ChangesView, ROW_HEIGHT, SplitRow, TreeRow, changes_tree};
use crate::ui::{self, A11yScrollArea as _, h_flex, v_flex};
use gpui::{
    AnyElement, Context, ListOffset, MouseButton, Pixels, ScrollStrategy, UniformListScrollHandle,
    list, prelude::*, px,
};

/// Below this body width the list goes above the diff.
pub(in crate::workspace) const STACK_BELOW: Pixels = px(640.);

#[derive(Default)]
pub(super) struct Fit {
    pub(super) files: UniformListScrollHandle,
}

impl ChangesView {
    /// The unified row at the top of the diff now, in either layout.
    pub(super) fn top_row(&self) -> usize {
        let ix = self.list.logical_scroll_top().item_ix;
        match self.split.get(ix) {
            Some(SplitRow::Full(r)) if self.prefs.split => *r,
            Some(SplitRow::Pair(l, r)) if self.prefs.split => l.or(*r).unwrap_or(0),
            _ if self.prefs.split => 0,
            _ => ix,
        }
    }

    /// Recomputes the split rows and resets the list for the current layout (clipped rows share one height;
    /// wrapped or commented ones are measured).
    pub(super) fn relayout(&mut self) {
        let rows = self.changes.as_ref().map_or(&[][..], |c| &c.rows[..]);
        self.split = if self.prefs.split {
            changes_tree::split_rows(rows)
        } else {
            Vec::new()
        };
        let n = if self.prefs.split {
            self.split.len()
        } else {
            rows.len()
        };
        if self.prefs.wrap || self.annotated {
            self.list.reset(n);
        } else {
            self.list.reset_with_uniform_height(n, px(ROW_HEIGHT));
        }
    }

    /// Scrolls the diff so row `row` (of the unified rows) is at the top, in either layout.
    pub(super) fn scroll_to_row(&mut self, row: usize) {
        let item_ix = if self.prefs.split {
            self.split.iter().position(|s| s.shows(row)).unwrap_or(0)
        } else {
            row
        };
        self.list.scroll_to(ListOffset {
            item_ix,
            offset_in_item: px(0.),
        });
    }

    /// Scrolls the file list so the row of `path` (repo-relative) shows.
    pub(super) fn keep_file_in_view(&self, path: &std::path::Path) {
        let Some(changes) = &self.changes else {
            return;
        };
        let row = self.tree.iter().position(
            |r| matches!(r, TreeRow::File { ix, .. } if changes.files.get(*ix).is_some_and(|f| f.path == path)),
        );
        if let Some(row) = row {
            self.fit.files.scroll_to_item(row, ScrollStrategy::Nearest);
        }
    }

    /// The file list and the diff, side by side or stacked by the tab's width, known before the first paint (#213).
    pub(super) fn render_body(
        &mut self,
        find_bar: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let view = cx.entity();
        ui::by_width(move |width, _, cx| {
            let stacked = width < STACK_BELOW;
            view.update(cx, |this, cx| this.layout_body(stacked, find_bar, cx))
        })
        .flex_1()
        .min_h_0()
        .w_full()
        .into_any_element()
    }

    fn layout_body(
        &mut self,
        stacked: bool,
        find_bar: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let files = self.files_column(stacked, cx);
        let diff = v_flex()
            .id("changes-diffs")
            .key_context(super::keys::DIFF_CONTEXT)
            .a11y_list_area(&self.list)
            .relative()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .when(!stacked, |d| d.h_full())
            .when(stacked, |d| d.w_full())
            // A click in the diff focuses the tab, so mod+F finds in it.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.focus.focus(window, cx)),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.finish_drag(window, cx)),
            )
            .children(find_bar)
            .child(
                list(self.list.clone(), cx.processor(Self::render_item))
                    .w_full()
                    .flex_1()
                    .min_h_0(),
            );
        let body = if stacked {
            v_flex().child(files).child(diff)
        } else {
            h_flex().items_start().child(files).child(diff)
        };
        body.debug_selector(move || {
            if stacked {
                "changes-stacked"
            } else {
                "changes-side"
            }
            .into()
        })
        .size_full()
        .into_any_element()
    }
}
