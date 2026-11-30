//! The Files tree's rows: chevron, icon, name and git mark, each row a tree item with its level and state that
//! opens a menu on a right press and drags into the composer. Rows a folder's opening adds fade in once.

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
        let now = cx.background_executor().now();
        let filtering = self.filter.tree.is_some();
        let terms = super::super::tree_model::terms(&self.filter.query);
        // A row's menu selects it: while the menu is open, that row also gets a ring, as T3 marks it (#127).
        let menu_row = self.menu.is_some().then(|| self.selected.clone()).flatten();
        let ring = vec![gpui::BoxShadow {
            color: theme.ring,
            offset: gpui::point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.),
            inset: true,
        }];
        // The filter's matched letters (#127), as the sidebar search marks its words, on a tint: a tree name is
        // already in the foreground.
        let hit = gpui::HighlightStyle {
            color: Some(theme.foreground),
            font_weight: Some(gpui::FontWeight::SEMIBOLD),
            background_color: Some(theme.warning.opacity(0.22)),
            ..Default::default()
        };
        range
            .filter_map(|ix| self.rows.get(ix).map(|r| (ix, r)))
            .map(|(ix, row)| {
                let pad = px(8. + INDENT * row.depth as f32);
                if let RowKind::More(n) = row.kind {
                    let text = if filtering {
                        "More matches. Refine the filter.".to_owned()
                    } else {
                        format!("Showing the first {n}")
                    };
                    return div()
                        .id(("file-tree-more", ix))
                        .test_support()
                        .role(gpui::accesskit::Role::Status)
                        .aria_label(text.clone())
                        .h(ROW)
                        .pl(pad + px(16.))
                        .flex()
                        .items_center()
                        .text_size(ui::META)
                        .text_color(theme.muted_foreground)
                        .child(text)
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
                let (menu_path, a11y_path) = (row.path.clone(), row.path.clone());
                let drag = super::DraggedFile {
                    root: self.root.clone(),
                    path: row.path.clone(),
                };
                let tree = cx.entity().downgrade();
                let since = self
                    .appeared
                    .get(super::super::tree_model::parent(&row.path))
                    .copied();
                let open = match row.kind {
                    RowKind::Dir { open } => Some(open),
                    _ => None,
                };
                let el = ui::tree_item(
                    h_flex().id(("file-tree-row", ix)),
                    name,
                    row.depth + 1,
                    open,
                )
                .test_support()
                // macOS: AXShowMenu opens the row menu (skyelab_ax_sys::patch_nodes).
                .accessibility_id(format!("{}file-tree:{}", ui::MENU_ID_PREFIX, row.path))
                .aria_selected(selected)
                .w_full()
                .h(ROW)
                .pl(pad)
                .pr_2()
                .gap_1()
                .rounded(ui::RADIUS_MD)
                .text_size(ui::META)
                .cursor_pointer()
                .hover(|s| s.bg(theme.accent.opacity(0.6)))
                .when(selected, |el| el.bg(theme.accent))
                .when(menu_row.as_deref() == Some(row.path.as_str()), |el| {
                    el.shadow(ring.clone())
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    window.focus(&this.focus, cx);
                    this.activate(&path, cx);
                }))
                .on_mouse_down(
                    gpui::MouseButton::Right,
                    cx.listener(move |this, e: &gpui::MouseDownEvent, window, cx| {
                        window.focus(&this.focus, cx);
                        this.open_row_menu(&menu_path, e.position, window, cx);
                    }),
                )
                .on_a11y_action(
                    gpui::accesskit::Action::ShowContextMenu,
                    move |_, window, cx| {
                        let _ = tree.update(cx, |t, cx| {
                            t.selected = Some(a11y_path.clone());
                            t.open_selected_menu(&super::OpenRowMenu, window, cx);
                        });
                    },
                )
                .on_drag(drag, |d, _, _, cx| super::menu::drag_chip(d, cx))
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
                        .child(
                            gpui::StyledText::new(row.name.clone()).with_highlights(
                                super::super::tree_model::name_matches(&row.name, &terms)
                                    .into_iter()
                                    .filter(|_| filtering)
                                    .map(|r| (r, hit)),
                            ),
                        ),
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
                .into_any_element();
                // Rows a folder's opening added settle in (Reduce Motion: GPUI draws the end state).
                match since {
                    Some(at) if now.saturating_duration_since(at) < ui::motion::FADE_FAST * 3 => {
                        let key = at.saturating_duration_since(self.born).as_nanos();
                        ui::motion::appear_row(
                            el,
                            gpui::ElementId::Name(
                                format!("file-tree-appear-{}-{key}", row.path).into(),
                            ),
                        )
                    }
                    _ => el,
                }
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
