//! The Files tree's rows: chevron, icon, name and git mark, each row a named button.

use super::tree_model::{Mark, RowKind};
use super::{FileTreePanel, INDENT, ROW};
use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::SkyeIcon;
use crate::ui::TestSupportExt as _;
use crate::ui::{Icon, h_flex};
use gpui::{Context, div, prelude::*, px};

impl FileTreePanel {
    pub(super) fn render_rows(
        &mut self,
        range: std::ops::Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let theme = cx.theme();
        range
            .filter_map(|ix| self.rows.get(ix).map(|r| (ix, r)))
            .map(|(ix, row)| {
                let pad = px(8. + INDENT * row.depth as f32);
                if let RowKind::More(n) = row.kind {
                    return div()
                        .h(ROW)
                        .pl(pad + px(16.))
                        .flex()
                        .items_center()
                        .text_size(ui::META)
                        .text_color(theme.muted_foreground)
                        .child(format!("Showing the first {n}"))
                        .into_any_element();
                }
                let mark = self.marks.file(&row.path);
                let changed = self.marks.dir_changed(&row.path);
                let mut name = row.path.clone();
                if let Some(mark) = mark {
                    name = format!("{name}, {}", mark.word());
                } else if changed {
                    name.push_str(", has changes");
                }
                let selected = self.selected.as_deref() == Some(row.path.as_str());
                let (chevron, icon) = match row.kind {
                    RowKind::Dir { open } => (
                        Some(if open {
                            SkyeIcon::ChevronDown
                        } else {
                            SkyeIcon::ChevronRight
                        }),
                        if open {
                            SkyeIcon::FolderOpen
                        } else {
                            SkyeIcon::Folder
                        },
                    ),
                    RowKind::Link => (None, SkyeIcon::Link),
                    _ => (None, super::super::file_icons::file_icon(&row.name)),
                };
                let path = row.path.clone();
                h_flex()
                    .id(("file-tree-row", ix))
                    .test_support()
                    .role(gpui::accesskit::Role::Button)
                    .aria_label(name)
                    .aria_selected(selected)
                    .when_some(
                        match row.kind {
                            RowKind::Dir { open } => Some(open),
                            _ => None,
                        },
                        |el, open| el.aria_expanded(open),
                    )
                    .h(ROW)
                    .pl(pad)
                    .pr_2()
                    .gap_1()
                    .rounded(ui::RADIUS_MD)
                    .text_size(ui::META)
                    .cursor_pointer()
                    .hover(|s| s.bg(theme.accent.opacity(0.6)))
                    .when(selected, |el| el.bg(theme.accent))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        window.focus(&this.focus, cx);
                        this.activate(&path, cx);
                    }))
                    .child(div().w(px(12.)).flex_none().children(
                        chevron.map(|c| Icon::new(c).size_3().text_color(theme.muted_foreground)),
                    ))
                    .child(
                        Icon::new(icon)
                            .size_3p5()
                            .text_color(theme.muted_foreground),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .when(mark.is_some(), |el| el.text_color(mark_color(mark, theme)))
                            .child(row.name.clone()),
                    )
                    .children(mark.map(|m| {
                        div()
                            .flex_none()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(mark_color(Some(m), theme))
                            .child(match m {
                                Mark::Modified => "M",
                                Mark::Added => "A",
                                Mark::Untracked => "U",
                                Mark::Conflict => "!",
                            })
                    }))
                    .when(changed && mark.is_none(), |el| {
                        el.child(
                            div()
                                .flex_none()
                                .size(px(6.))
                                .rounded_full()
                                .bg(theme.info.opacity(0.75)),
                        )
                    })
                    .into_any_element()
            })
            .collect()
    }
}

fn mark_color(mark: Option<Mark>, theme: &ui::Theme) -> gpui::Hsla {
    match mark {
        Some(Mark::Added | Mark::Untracked) => theme.success,
        Some(Mark::Conflict) => theme.danger,
        // T3 gives modified files a muted blue, as the Changes tree does.
        _ => theme.info.opacity(0.75),
    }
}
