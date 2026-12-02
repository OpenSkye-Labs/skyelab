//! The sidebar's thread search row: the field, then Saved views, Projects and New thread.

use super::sidebar_scope::scope_button;
use super::sidebar_views::views_button;
use super::*;
use crate::ui::SkyeIcon;
use crate::ui::{TextField, TextInput};
use crate::workspace::dispatch;

/// `icon`: the search icon's color.
pub(super) fn search_row(
    search: &Entity<TextInput>,
    scope: Option<ScopeMenu>,
    focus: &FocusHandle,
    icon: gpui::Hsla,
) -> impl IntoElement {
    // The field wants 200 px: narrower than that beside the buttons (the default width included),
    // it takes the whole row and the buttons wrap under it, so a typed phrase stays readable (#93).
    h_flex()
        .flex_wrap()
        .justify_end()
        .px_2()
        .pb_2()
        .gap_1()
        .child(
            div()
                .key_context(super::sidebar::SEARCH_CONTEXT)
                .flex_grow(1.)
                .flex_basis(gpui::px(200.))
                .min_w_0()
                .child(
                    TextField::new(search)
                        .small()
                        .cleanable(true)
                        .accessibility_label("Search threads")
                        .accessibility_id("sidebar-search")
                        .prefix(Icon::new(SkyeIcon::Search).size_3p5().text_color(icon)),
                ),
        )
        .child(
            h_flex()
                .gap_1()
                .children(scope.clone().map(|scope| views_button(scope, focus)))
                .children(scope.clone().map(|scope| scope_button(scope, focus)))
                .child(
                    Button::new("sidebar-new-thread")
                        .ghost()
                        .small()
                        .icon(SkyeIcon::NewThread)
                        .tooltip("New thread")
                        .on_click(|_, window, cx| {
                            dispatch(Box::new(super::super::NewThread), window, cx)
                        }),
                ),
        )
}
