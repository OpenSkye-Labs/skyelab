//! One tab of a group's strip (`Tabs::tab_bar`): its focus, floor and cap, its cut title, and its click.

use super::TabGroupContext;
use super::tabs::{TAB_H, TAB_INNER_H, TAB_PAD_X, TAB_TITLE_FLOOR, Tabs};
use crate::{ActiveTheme as _, TabList, h_flex};
use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
    relative,
};

impl Tabs {
    pub(super) fn tab(
        &self,
        list: &TabList,
        group: &TabGroupContext,
        ix: usize,
        selected: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let panel = &group.panels()[ix];
        let collapsed = group.is_collapsed();
        let label = panel
            .tab_name(cx)
            .unwrap_or_else(|| panel.panel_name(cx).into());
        let title = panel.title(window, cx);
        // The title's own width, from a second copy laid out alone in the tab's text style: a tab shrinks to keep
        // this or the floor, whichever is narrower.
        let natural = div()
            .text_sm()
            .line_height(relative(1.25))
            .whitespace_nowrap()
            .child(panel.title(window, cx))
            .into_any_element()
            .layout_as_root(gpui::AvailableSpace::min_size(), window, cx)
            .width;
        let theme = cx.theme();
        // The first tab meets the bar's start edge, so it drops that border.
        let start_border = if ix == 0 { px(0.) } else { px(1.) };
        let chrome = TAB_PAD_X * 2. + start_border + px(1.);
        let (ring, border, hover_fg) = (theme.ring, theme.border, theme.tab_active_foreground);
        let group_ = group.clone();
        let focus = panel.focus_handle(cx);
        list.tab(ix, label)
            .focus_visible(move |s| {
                s.shadow(vec![gpui::BoxShadow {
                    color: ring,
                    offset: gpui::point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(2.),
                    inset: true,
                }])
            })
            .relative()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_1()
            .items_center()
            // Tabs shrink before the strip scrolls one out of sight, never below their floor (#104). They split a
            // crowded strip evenly, each capped at its own width (a zero basis, an equal grow): a long title gives
            // way, and a short one beside it stays whole.
            .min_w(natural.min(TAB_TITLE_FLOOR) + chrome)
            .max_w(natural + chrome)
            .flex_basis(px(0.))
            .flex_grow(100.)
            .flex_shrink(1.)
            .h(TAB_H)
            .overflow_hidden()
            .text_sm()
            .border_l(start_border)
            .border_r(px(1.))
            .map(|t| {
                if selected {
                    t.text_color(theme.tab_active_foreground)
                        .bg(theme.tab_active)
                        .border_color(border)
                } else {
                    t.text_color(theme.tab_foreground)
                        .border_color(gpui::transparent_black())
                        .hover(move |s| s.text_color(hover_fg))
                }
            })
            .debug_selector(move || format!("dock-tab-{ix}"))
            .child(
                h_flex()
                    .flex_1()
                    .h(TAB_INNER_H)
                    .line_height(relative(1.25))
                    .min_w_0()
                    .whitespace_nowrap()
                    // Cut in the middle: titles that differ only at the end ("Side chat" / "Side chat 2") stay
                    // apart (#174), and a file keeps its extension.
                    .text_ellipsis_middle()
                    .justify_center()
                    .overflow_hidden()
                    .px(TAB_PAD_X)
                    // A box that can shrink: a text that is itself the flex item keeps its whole width, so it would be
                    // clipped instead of cut with an ellipsis.
                    .child(div().min_w_0().overflow_hidden().child(title)),
            )
            // The change scrolls the tab fully in (#179): a click can land on the visible part of a cut tab, and a key
            // can pick one out of view. A whole tab doesn't move.
            .on_click(move |_, window, cx| {
                group_.select_tab(ix, window, cx);
                // The engine moves focus into the panel only when the tab changes; a click on the shown tab focuses it too.
                if !collapsed {
                    focus.focus(window, cx);
                }
            })
            .into_any_element()
    }
}
