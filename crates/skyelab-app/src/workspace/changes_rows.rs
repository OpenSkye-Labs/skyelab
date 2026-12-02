//! Drawing the Changes tab's rows: the diff (unified or side by side, clipped or wrapped, find matches tinted) and
//! the file tree beside it.

use super::ChangesView;
use crate::ui;
use crate::ui::A11yScrollArea as _;
use crate::ui::ActiveTheme as _;
use crate::ui::Checkbox;
use crate::ui::SkyeIcon;
use crate::ui::TestSupportExt as _;
use crate::ui::{Icon, h_flex};
use crate::workspace::changes_model::{LineKind, Row};
use crate::workspace::changes_tree::{SplitRow, TreeRow, slash_path};
use names::{file_label, folder_label};

#[path = "changes_names.rs"]
pub(super) mod names;
use gpui::{
    AnyElement, App, Context, FontWeight, Hsla, SharedString, Window, div, prelude::*, px,
    uniform_list,
};
use skyelab_git::ChangeKind;
use std::ops::Range;

const ROW_HEIGHT: f32 = 20.;
/// A line number's column and the sign's: the gutter a click comments from spans them.
const NUM_W: f32 = 44.;
const SIGN_W: f32 = 14.;
/// The file tree's rows, T3's 28.
const FILE_ROW_HEIGHT: f32 = 28.;
/// Indent per tree level.
const TREE_INDENT: f32 = 12.;

impl ChangesView {
    pub(super) fn toggle_folder(&mut self, path: &std::path::Path, cx: &mut Context<Self>) {
        if !self.collapsed.remove(path) {
            self.collapsed.insert(path.to_path_buf());
        }
        self.rebuild_tree();
        cx.notify();
    }

    /// Item `ix` of the diff list: a unified row, or a side-by-side one in split mode.
    pub(super) fn render_item(
        &mut self,
        ix: usize,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(changes) = &self.changes else {
            return div().into_any_element();
        };
        // The unified rows this item shows (annotations ending there go under it), and its old and new side's rows.
        let over = match self.split.get(ix) {
            Some(SplitRow::Pair(l, r)) if self.prefs.split => Some((*l, *r)),
            Some(SplitRow::Full(i)) if self.prefs.split => Some((Some(*i), Some(*i))),
            _ if self.prefs.split => None,
            _ => Some((Some(ix), Some(ix))),
        };
        let (shown, halves): (Vec<usize>, Vec<(usize, bool)>) = match self.split.get(ix) {
            Some(SplitRow::Pair(l, r)) if self.prefs.split => {
                let sides = [(*l, true), (*r, false)];
                let sides: Vec<(usize, bool)> = sides
                    .into_iter()
                    .filter_map(|(i, left)| Some((i?, left)))
                    .collect();
                (sides.iter().map(|s| s.0).collect(), sides)
            }
            Some(SplitRow::Full(i)) if self.prefs.split => (vec![*i], Vec::new()),
            _ if self.prefs.split => (Vec::new(), Vec::new()),
            _ => (vec![ix], Vec::new()),
        };
        let is_line = |i: usize| matches!(changes.rows.get(i), Some(Row::Line { .. }));
        let unified_gutter = (halves.is_empty())
            .then(|| shown.first().copied().filter(|&i| is_line(i)))
            .flatten()
            .map(|i| self.gutter(i, 2. * NUM_W + SIGN_W, false, cx));
        let mut gutters: Vec<(bool, Option<AnyElement>)> = halves
            .iter()
            .map(|&(i, left)| (left, Some(self.gutter(i, NUM_W + SIGN_W, left, cx))))
            .collect();
        let picked = shown.iter().any(|&i| self.picked(i));
        let notes = self.annotations(|i| shown.contains(&i), cx);
        let theme = cx.theme();
        let wrap = self.prefs.wrap;
        let base = h_flex()
            .id(("diff-row", ix))
            .relative()
            .w_full()
            .items_start()
            .font_family(theme.mono_font_family.clone())
            .text_xs()
            .map(|d| {
                if wrap {
                    d.min_h(px(ROW_HEIGHT))
                } else {
                    d.h(px(ROW_HEIGHT)).overflow_hidden().whitespace_nowrap()
                }
            });
        let (row, mark) = if self.prefs.split {
            match self.split.get(ix) {
                Some(SplitRow::Pair(l, r)) => {
                    let mark = [*l, *r]
                        .into_iter()
                        .flatten()
                        .filter_map(|i| self.find.mark(i))
                        .max();
                    let mut half = |i: Option<usize>, left: bool| {
                        let line = i.and_then(|i| match changes.rows.get(i) {
                            Some(Row::Line {
                                old,
                                new,
                                kind,
                                text,
                            }) => Some((*old, *new, *kind, text.clone())),
                            _ => None,
                        });
                        let el = div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .flex()
                            .overflow_hidden();
                        let el = el.children(
                            gutters
                                .iter_mut()
                                .find(|(l, _)| *l == left)
                                .and_then(|(_, g)| g.take()),
                        );
                        match line {
                            Some((old, new, kind, text)) => {
                                let n = if left { old } else { new };
                                el.child(line_parts(
                                    h_flex().w_full().items_start(),
                                    (n, None),
                                    kind,
                                    text.into(),
                                    wrap,
                                    mark_bg(mark, theme),
                                    theme,
                                ))
                            }
                            None => el.bg(theme.muted.opacity(0.5)),
                        }
                    };
                    let row = base
                        .child(half(*l, true))
                        .child(div().w(px(1.)).flex_none().h_full().bg(theme.border))
                        .child(half(*r, false));
                    (row, mark)
                }
                Some(SplitRow::Full(i)) => (self.full_row(base, *i, cx), self.find.mark(*i)),
                None => return div().into_any_element(),
            }
        } else {
            (self.full_row(base, ix, cx), self.find.mark(ix))
        };
        let theme = cx.theme();
        let (picked_bg, mark_bg) = (theme.primary.opacity(0.08), mark_bg(mark, theme));
        let row = row
            .when_some(mark_bg, |d, bg| d.bg(bg))
            // Over the row, so the added and removed tints still show under it.
            .when(picked, |d| {
                d.child(div().absolute().inset_0().bg(picked_bg))
            })
            .children(unified_gutter)
            .when_some(over, |d, rows| {
                d.on_mouse_move(
                    cx.listener(move |this, e, window, cx| this.drag_over(rows, e, window, cx)),
                )
            });
        if notes.is_empty() {
            return row.into_any_element();
        }
        gpui::div()
            .w_full()
            .flex()
            .flex_col()
            .child(row)
            .children(notes)
            .into_any_element()
    }

    /// Row `ix` across the whole width: a file or hunk header, a placeholder, or a unified line.
    fn full_row(
        &self,
        base: gpui::Stateful<gpui::Div>,
        ix: usize,
        cx: &App,
    ) -> gpui::Stateful<gpui::Div> {
        let theme = cx.theme();
        let Some(changes) = &self.changes else {
            return base;
        };
        match changes.rows.get(ix) {
            Some(Row::File(i)) => {
                let f = &changes.files[*i];
                let name = match &f.old_path {
                    Some(old) => format!("{} → {}", old.display(), f.path.display()),
                    None => f.path.display().to_string(),
                };
                // T3's file header: sans 12, medium, on the muted surface with a hairline.
                base.h(px(ROW_HEIGHT))
                    .items_center()
                    .px_3()
                    .gap_2()
                    .bg(theme.muted)
                    .border_t_1()
                    .border_color(theme.border)
                    .font_family(theme.font_family.clone())
                    .font_weight(FontWeight::MEDIUM)
                    .child(kind_badge(f.kind, cx))
                    // A long path keeps its folder's start and the file's name, cut in the middle (#211).
                    .child(
                        crate::workspace::shown_text::label(
                            format!("diff-file:{}", f.path.display()),
                            name,
                        )
                        .min_w_0()
                        .text_ellipsis_middle(),
                    )
            }
            Some(Row::Hunk(h)) => base
                .items_center()
                .px_3()
                .font_family(theme.font_family.clone())
                .text_size(ui::MICRO)
                .text_color(theme.muted_foreground)
                .child(h.clone()),
            Some(Row::Placeholder(p)) => base
                .px_2()
                .italic()
                .text_color(theme.muted_foreground)
                .child(*p),
            Some(Row::TooLarge(n)) => base
                .px_2()
                .italic()
                .text_color(theme.muted_foreground)
                .child(format!(
                    "Diff too large: {n} lines. Open it in a terminal or editor."
                )),
            Some(Row::Line {
                old,
                new,
                kind,
                text,
            }) => line_parts(
                base,
                (*old, Some(*new)),
                *kind,
                text.clone().into(),
                self.prefs.wrap,
                mark_bg(self.find.mark(ix), theme),
                theme,
            ),
            None => base,
        }
    }

    /// The file list's column: a tree for assistive tech (#106); the list takes no role, so its column carries it.
    /// `stacked`: above the diff across the tab (`changes_fit`), as tall as its rows up to a third of the tab.
    pub(super) fn files_column(&mut self, stacked: bool, cx: &mut Context<Self>) -> AnyElement {
        let rows = self.tree.len() as f32;
        div()
            .id("changed-files-tree")
            .debug_selector(|| "changed-files-tree".into())
            .a11y_uniform_list_area()
            .role(gpui::accesskit::Role::Tree)
            .aria_label("Changed files")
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
    pub(super) fn render_files(
        &mut self,
        range: Range<usize>,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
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
                    .cursor_pointer()
                    .hover(|s| s.bg(theme.accent));
                match r {
                    TreeRow::Dir {
                        path, label, open, ..
                    } => {
                        let path = path.clone();
                        let tip = SharedString::from(slash_path(&path));
                        ui::tree_item(row, label.clone(), depth + 1, Some(*open))
                            .test_support()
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
                        let commits =
                            self.scope == super::changes_model::Scope::Working && self.pr.is_none();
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
                            .test_support()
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
                }
                .into_any_element()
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

/// The tint of a row holding a find match (`Some(true)`: the current one).
fn mark_bg(mark: Option<bool>, theme: &crate::ui::Theme) -> Option<Hsla> {
    mark.map(|current| theme.warning.opacity(if current { 0.22 } else { 0.08 }))
}

fn kind_badge(kind: ChangeKind, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let (letter, color) = match kind {
        ChangeKind::Added => ("A", theme.success),
        ChangeKind::Deleted => ("D", theme.danger),
        ChangeKind::Renamed => ("R", theme.info),
        ChangeKind::Copied => ("C", theme.info),
        // T3 gives modified files a muted blue so added and deleted ones lead.
        ChangeKind::Modified | ChangeKind::TypeChanged => ("M", theme.info.opacity(0.75)),
        ChangeKind::Unmerged => ("U", theme.danger),
    };
    div()
        .w(px(12.))
        .flex_none()
        .font_weight(FontWeight::BOLD)
        .text_color(color)
        .child(letter)
}

/// A line's number column(s), sign and text on `base`; `second` is the new-side number in a unified row (`None`:
/// one column, a split half). `wrap` lets the text wrap under itself.
fn line_parts<E: ParentElement + Styled>(
    base: E,
    (first, second): (Option<u32>, Option<Option<u32>>),
    kind: LineKind,
    text: SharedString,
    wrap: bool,
    // A find match's tint on the row: in a unified row it replaces the line's own, in a split half it lies under it.
    mark: Option<Hsla>,
    theme: &crate::ui::Theme,
) -> E {
    let num = |n: Option<u32>| {
        div()
            .w(px(NUM_W))
            .flex_none()
            .text_right()
            .pr_2()
            .text_color(theme.muted_foreground)
            .child(n.map(|n| n.to_string()).unwrap_or_default())
    };
    // The timeline's diff colors, so a change reads the same in both.
    let tint = crate::workspace::diff_view::colors(kind, theme);
    let sign = match kind {
        LineKind::Context => " ",
        LineKind::Added => "+",
        LineKind::Removed => "-",
    };
    let bg: Option<Hsla> = tint.map(|t| t.0);
    // A line cut at the pane's edge fades out there instead of stopping mid-letter (#211), into what is under it.
    let page = mark.map_or(theme.background, |m| theme.background.blend(m));
    let under = match (bg, mark, second) {
        (_, Some(_), Some(_)) | (None, _, _) => page,
        (Some(bg), _, _) => page.blend(bg),
    };
    let text = div()
        .relative()
        .flex_1()
        .min_w_0()
        .when(wrap, |d| d.whitespace_normal())
        .child(text.clone())
        .when(!wrap, |d| {
            d.child(crate::ui::edge_fade::cut_fade(text, under))
        });
    let base = match bg {
        Some(bg) => base.bg(bg),
        None => base,
    };
    base.child(num(first))
        .children(second.map(num))
        .child(
            div()
                .w(px(SIGN_W))
                .flex_none()
                .when_some(tint, |d, t| d.text_color(t.2))
                .child(sign),
        )
        .child(text)
}
