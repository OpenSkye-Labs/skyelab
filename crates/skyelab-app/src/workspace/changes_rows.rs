//! Drawing the Changes tab's rows: the diff (unified or side by side, clipped or wrapped, find matches tinted) and
//! the file tree beside it.

use super::ChangesView;
use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::h_flex;
use crate::workspace::changes_model::{LineKind, Row};
use crate::workspace::changes_tree::SplitRow;

#[path = "changes_files.rs"]
mod files;
#[path = "changes_names.rs"]
pub(super) mod names;
#[cfg(test)]
pub(in crate::workspace) use files::file_rows_built;
use gpui::{AnyElement, App, Context, FontWeight, Hsla, SharedString, Window, div, prelude::*, px};
use skyelab_git::ChangeKind;

const ROW_HEIGHT: f32 = 20.;
/// A line number's column and the sign's: the gutter a click comments from spans them.
const NUM_W: f32 = 44.;
const SIGN_W: f32 = 14.;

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
        window: &mut Window,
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
            .map(|i| self.gutter(i, 2. * NUM_W + SIGN_W, false, window, cx));
        let mut gutters: Vec<(bool, Option<AnyElement>)> = halves
            .iter()
            .map(|&(i, left)| (left, Some(self.gutter(i, NUM_W + SIGN_W, left, window, cx))))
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
        let ring = self.diff_ring(&shown, window, cx);
        let row = row
            .when_some(mark_bg, |d, bg| d.bg(bg))
            // Over the row, so the added and removed tints still show under it.
            .when(picked, |d| {
                d.child(div().absolute().inset_0().bg(picked_bg))
            })
            .children(unified_gutter)
            .children(ring)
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
}

/// The tint of a row holding a find match (`Some(true)`: the current one).
fn mark_bg(mark: Option<bool>, theme: &crate::ui::Theme) -> Option<Hsla> {
    mark.map(|current| theme.warning.opacity(if current { 0.22 } else { 0.08 }))
}

pub(super) fn kind_badge(kind: ChangeKind, cx: &App) -> impl IntoElement {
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
