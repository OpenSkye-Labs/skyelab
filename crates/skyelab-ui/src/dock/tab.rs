//! One tab of a group's strip (`Tabs::tab_bar`): its focus, floor and cap, its cut title, and its click.

use super::TabGroupContext;
use super::tabs::{TAB_H, TAB_INNER_H, TAB_PAD_X, TAB_TITLE_FLOOR, Tabs};
use crate::{ActiveTheme as _, TabList, h_flex};
use gpui::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _,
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
        // Where the tab showed last frame, so a tab scrolled past the strip reads as off-screen (#186).
        let shown = window
            .use_keyed_state(
                ElementId::NamedInteger(
                    "dock-tab-shown".into(),
                    (group.placement() as u64) << 32 | ix as u64,
                ),
                cx,
                |_, _| crate::A11yShown::default(),
            )
            .read(cx)
            .clone();
        let theme = cx.theme();
        // The first tab meets the bar's start edge, so it drops that border.
        let start_border = if ix == 0 { px(0.) } else { px(1.) };
        let chrome = TAB_PAD_X * 2. + start_border + px(1.);
        let (ring, border, hover_fg) = (theme.ring, theme.border, theme.tab_active_foreground);
        let group_ = group.clone();
        let focus = panel.focus_handle(cx);
        let pick = std::rc::Rc::new(move |window: &mut Window, cx: &mut App| {
            group_.select_tab(ix, window, cx);
            // The engine moves focus into the panel only when the tab changes; a pick of the shown tab focuses it too.
            if !collapsed {
                focus.focus(window, cx);
            }
        });
        let (click, press) = (pick.clone(), pick.clone());
        // The app opens a menu on a right press over an expanded group with a tab menu (`Panel::tab_menu`):
        // AXShowMenu then opens it (#168).
        let menu_id = (!collapsed && group.panels().iter().any(|p| p.tab_menu(cx))).then(|| {
            format!(
                "{}dock-tab-{}",
                crate::MENU_ID_PREFIX,
                panel.panel_id(cx).as_u64()
            )
        });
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
            .when_some(menu_id, |t, id| t.accessibility_id(id))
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
                    .child(
                        div()
                            .debug_selector(move || format!("dock-tab-title-{ix}"))
                            .min_w_0()
                            .overflow_hidden()
                            .child(title),
                    ),
            )
            // The change scrolls the tab fully in (#179): a click can land on the visible part of a cut tab, and a key
            // can pick one out of view. A whole tab doesn't move.
            .on_click(move |_, window, cx| click(window, cx))
            // GPUI's fallback for an AXPress clicks the node's centre, which for a tab scrolled out of the strip lands
            // on whatever is drawn there (#186): the press picks the tab itself.
            .on_a11y_action(gpui::accesskit::Action::Click, move |_, window, cx| {
                press(window, cx)
            })
            // AXScrollToVisible (#201): the kit's handler turns only a vertical wheel, so a tab scrolled out sideways
            // stayed out (zero-wide on screen) and a client that scrolls before it presses gave up on it.
            .on_a11y_action(gpui::accesskit::Action::ScrollIntoView, {
                let scroll = self.scroll.clone();
                move |_, window, _| {
                    scroll.scroll_to_item(ix);
                    window.refresh();
                }
            })
            .map(|t| {
                #[cfg(test)]
                let t =
                    t.on_action(move |_: &crate::button::A11yPress, window, cx| pick(window, cx));
                t
            })
            .map(|t| crate::a11y_clipped(t, shown))
            .into_any_element()
    }
}
