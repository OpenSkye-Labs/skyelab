//! How the Changes tab fits its width (#201): the file list beside the diff, or above it below [`STACK_BELOW`], where
//! a 160 px column would cut every name to a letter or two. Stacked, the list spans the tab, scrolls in at most a
//! third of its height and keeps the file last jumped to in view; its ticks and rows are the same either way.

use super::{ChangesView, TreeRow};
use crate::ui::{self, A11yScrollArea as _, h_flex, v_flex};
use gpui::{
    AnyElement, Context, MouseButton, Pixels, ScrollStrategy, UniformListScrollHandle, list,
    prelude::*, px,
};

/// Below this body width the list goes above the diff.
pub(in crate::workspace) const STACK_BELOW: Pixels = px(640.);

#[derive(Default)]
pub(super) struct Fit {
    pub(super) files: UniformListScrollHandle,
}

impl ChangesView {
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
