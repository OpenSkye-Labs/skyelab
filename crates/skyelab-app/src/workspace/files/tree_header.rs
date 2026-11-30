//! The Files tab's header strip, as T3's: Refresh, the path filter, and one Expand all / Collapse all toggle.

use super::FileTreePanel;
use crate::ui::{self, ActiveTheme as _, Icon, SkyeIcon, TextField, h_flex, icon_button};
use gpui::{Context, IntoElement, ParentElement as _, Styled as _, Window, px};

impl FileTreePanel {
    pub(super) fn render_header(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        self.sync_filter_field(window, cx);
        let theme = cx.theme();
        let collapse = self.expanded_all;
        h_flex()
            .h(px(40.))
            .flex_none()
            .px_2()
            .gap_1()
            .border_b_1()
            .border_color(theme.border)
            .child(
                icon_button("file-tree-refresh", SkyeIcon::RefreshCw)
                    .xsmall()
                    .tooltip("Refresh files")
                    .on_click(cx.listener(|this, _, _, cx| this.refresh_now(cx))),
            )
            .child(
                gpui::div().flex_1().min_w_0().child(
                    TextField::new(&self.filter.input)
                        .xsmall()
                        .cleanable(true)
                        .accessibility_label("Filter files")
                        .prefix(
                            Icon::new(SkyeIcon::Search)
                                .size_3p5()
                                .text_color(theme.muted_foreground),
                        ),
                ),
            )
            .child(
                icon_button(
                    "file-tree-expand-all",
                    if collapse {
                        SkyeIcon::ChevronsDownUp
                    } else {
                        SkyeIcon::ChevronsUpDown
                    },
                )
                .xsmall()
                .tooltip(if collapse {
                    "Collapse all folders"
                } else {
                    "Expand all folders"
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    if collapse {
                        this.collapse_all(cx)
                    } else {
                        this.expand_all(cx)
                    }
                })),
            )
            .text_size(ui::META)
    }
}
