//! The Changes panel's file list: the Changed files tree beside (or above) the diff.

use super::ChangesView;
use super::kind_badge;
use super::names::{file_label, folder_label};
use crate::ui;
use crate::ui::A11yScrollArea as _;
use crate::ui::ActiveTheme as _;
use crate::ui::Checkbox;
use crate::ui::SkyeIcon;
use crate::ui::{Icon, h_flex};
use crate::workspace::changes_tree::{TreeRow, slash_path};
use gpui::{AnyElement, Context, SharedString, div, prelude::*, px, uniform_list};
use std::ops::Range;

/// The file tree's rows, T3's 28.
const FILE_ROW_HEIGHT: f32 = 28.;
/// Indent per tree level.
const TREE_INDENT: f32 = 12.;

impl ChangesView {
    /// The file list's column: a tree for assistive tech (#106); the list takes no role, so its column carries it.
    /// `stacked`: above the diff across the tab (`changes_fit`), as tall as its rows up to a third of the tab.
    pub(in crate::workspace) fn files_column(
        &mut self,
        stacked: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let rows = self.tree.len() as f32;
        div()
            .id("changed-files-tree")
            .debug_selector(|| "changed-files-tree".into())
            .a11y_uniform_list_area()
            .role(gpui::accesskit::Role::Tree)
            .aria_label("Changed files")
            .key_context(super::super::keys::TREE_CONTEXT)
            .flex_none()
            .border_color(cx.theme().border)
            .map(|d| {
                if stacked {
                    d.w_full()
                        .h(px(rows * FILE_ROW_HEIGHT + 8.))
                        .max_h(gpui::relative(0.34))
                        .border_b_1()
                } else {
                    // T3's 40% share; the floor keeps a name's extension whole and leaves a narrow panel's diff 128 px.
                    d.w(gpui::relative(0.4))
                        .min_w(px(160.))
                        .max_w(px(320.))
                        .h_full()
                        .border_r_1()
                }
            })
            .child(
                uniform_list(
                    "changed-files",
                    self.tree.len(),
                    cx.processor(|this, range, window, cx| this.render_files(range, window, cx)),
                )
                .track_scroll(&self.fit.files)
                .size_full()
                .py_1(),
            )
            .into_any_element()
    }

    /// The file tree's visible rows: a folder click folds it, a file click scrolls the diff to it.
    pub(in crate::workspace) fn render_files(
        &mut self,
        range: Range<usize>,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let stop = self.tree_stop(&range);
        let handle = self.keys.tree.clone().tab_stop(true);
        let theme = cx.theme();
        let Some(changes) = &self.changes else {
            return Vec::new();
        };
        range
            .filter_map(|ix| self.tree.get(ix).map(|r| (ix, r)))
            .map(|(ix, r)| {
                #[cfg(test)]
                FILE_ROWS_BUILT.with(|n| n.set(n.get() + 1));
                let depth = match r {
                    TreeRow::Dir { depth, .. } | TreeRow::File { depth, .. } => *depth,
                };
                let row = h_flex()
                    .id(("file", ix))
                    .w_full()
                    .h(px(FILE_ROW_HEIGHT))
                    .pl(px(8. + TREE_INDENT * depth as f32))
                    .pr_2()
                    .gap_1p5()
                    .text_size(ui::META)
                    .rounded(ui::RADIUS_MD)
                    // The focus ring recolors this border (`focusable`).
                    .border_1()
                    .border_color(gpui::transparent_black())
                    .cursor_pointer()
                    .hover(|s| s.bg(theme.accent));
                let row = match r {
                    TreeRow::Dir {
                        path, label, open, ..
                    } => {
                        let path = path.clone();
                        let tip = SharedString::from(slash_path(&path));
                        ui::tree_item(row, label.clone(), depth + 1, Some(*open))
                            .tooltip(move |window, cx| {
                                ui::Tooltip::new(tip.clone()).build(window, cx)
                            })
                            .text_color(theme.muted_foreground)
                            .child(
                                Icon::new(if *open {
                                    SkyeIcon::ChevronDown
                                } else {
                                    SkyeIcon::ChevronRight
                                })
                                .size_3(),
                            )
                            .child(folder_label(&path, label, window))
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.toggle_folder(&path, cx)),
                            )
                    }
                    TreeRow::File {
                        ix: file, label, ..
                    } => {
                        let f = &changes.files[*file];
                        let (row_ix, path) = (f.first_row, f.path.clone());
                        let ticked = self.selected.contains(&f.path);
                        let active = self.active_file.as_ref() == Some(&f.path);
                        // Ticks pick files to commit: only the working tree commits, never a PR's diff.
                        let commits = self.scope == crate::workspace::changes_model::Scope::Working
                            && self.pr.is_none();
                        let tick = commits.then(|| {
                            Checkbox::new(SharedString::from(format!("pick-{}", f.path.display())))
                                .xsmall()
                                .checked(ticked)
                                .accessibility_label(format!("Stage {}", label))
                                .on_click(cx.listener({
                                    let path = path.clone();
                                    move |this, _, _, cx| this.toggle_tick(path.clone(), cx)
                                }))
                        });
                        let tip = SharedString::from(slash_path(&f.path));
                        ui::tree_item(row, label.clone(), depth + 1, None)
                            .aria_selected(active)
                            .tooltip(move |window, cx| {
                                ui::Tooltip::new(tip.clone()).build(window, cx)
                            })
                            .when(active, |d| d.bg(theme.accent))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.scroll_to_row(row_ix);
                                this.active_file = Some(path.clone());
                                cx.notify();
                            }))
                            .children(tick)
                            .child(kind_badge(f.kind, cx))
                            .child(file_label(&f.path, label, window))
                    }
                };
                let focus = (stop == Some(ix)).then(|| handle.clone());
                crate::workspace::panels::focusable(row, focus, window, theme.ring)
            })
            .collect()
    }
}

#[cfg(test)]
thread_local! {
    static FILE_ROWS_BUILT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many file sidebar rows have been built on this thread, so tests can check only visible ones are.
#[cfg(test)]
pub(in crate::workspace) fn file_rows_built() -> usize {
    FILE_ROWS_BUILT.with(|n| n.get())
}
