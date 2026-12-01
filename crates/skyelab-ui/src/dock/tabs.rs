//! Our look for one tab group: its title bar (one panel) or tab bar (several), the toolbar with the zoom button and
//! the "…" menu, and the shown panel drawn as a cached view.

use super::wheel::SidewaysWheel;
use super::{
    ClosePanel, PanelControl, TabGroupContext, TabGroupRenderer, ToggleZoom, zoom_control,
};
use crate::{
    A11yScrollArea as _, ActiveTheme as _, Button, Icon, PopupMenuItem, SkyeIcon, TabList, h_flex,
};
use gpui::{
    Anchor, AnyElement, AnyView, App, Div, Empty, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, ScrollHandle, Stateful, StatefulInteractiveElement as _,
    StyleRefinement, Styled as _, Window, div, prelude::FluentBuilder as _, px, relative, rems,
};
use std::{cell::Cell, rc::Rc};

/// A tab's height, and its label box's (one pixel under the bar's bottom border).
const TAB_H: Pixels = px(32.);
const TAB_INNER_H: Pixels = px(30.);
const TAB_PAD_X: Pixels = px(12.);
/// How much of a title a tab keeps when the strip is short of room (a word like "Changes" whole, or "Side c…t 2";
/// #104, #188): past that the strip scrolls (#179). A title narrower than this keeps its whole width.
const TAB_TITLE_FLOOR: Pixels = px(80.);
/// The widest a strip's edge fade draws over tabs scrolled past that edge (T3's scroll fade, 1.5 rem).
const EDGE_FADE: Pixels = px(24.);

/// How wide the strip's left and right fades draw: up to [`EDGE_FADE`], no wider than what hides past each edge.
fn edge_fades(scroll: &ScrollHandle) -> (Pixels, Pixels) {
    let (gone, max) = (-scroll.offset().x, scroll.max_offset().x);
    let fade = |hidden: Pixels| {
        if hidden > px(0.5) {
            hidden.min(EDGE_FADE)
        } else {
            px(0.)
        }
    };
    (fade(gone), fade(max - gone))
}

/// The toolbar's ghost button at the old kit's extra-small size (1.25 rem, a 0.75 rem icon, the theme's radius),
/// so the tab bar keeps its look: smaller than our smallest `Size`, and not a tab stop.
fn tool_button(id: &'static str, icon: SkyeIcon, cx: &App) -> Button {
    Button::new(id)
        .ghost()
        .xsmall()
        .tab_stop(false)
        .size(rems(1.25))
        .px_0()
        .rounded(cx.theme().radius)
        // Held (zoomed, menu open) in the old kit's ghost fill, as these buttons always were.
        .held_bg(cx.theme().secondary_active)
        .child(
            Icon::new(icon)
                .size_3()
                .text_color(cx.theme().secondary_foreground),
        )
}

/// One group's renderer; the engine asks for one per group, so the tab bar's scroll position is that group's.
#[derive(Default)]
pub(super) struct Tabs {
    scroll: ScrollHandle,
    /// The shown tab the last frame drew: a change scrolls the new one into view.
    last_active: Rc<Cell<Option<usize>>>,
}

impl Tabs {
    /// The zoom button (when the panel offers it there) and the "…" menu.
    fn toolbar(&self, group: &TabGroupContext, cx: &App) -> Div {
        if group.is_collapsed() {
            return div();
        }
        let zoomed = group.is_zoomed();
        let control = zoom_control(group, cx);
        let toolbar_zoom = control == Some(PanelControl::Both);
        let menu_zoom = control.is_some();
        let closable = group.is_closable();
        let panel = group.active_panel().cloned();
        // Named by the shown tab: the terminal drawer and the tools panel each draw one (#175).
        let menu_name = match &panel {
            Some(p) => format!(
                "More actions: {}",
                p.tab_name(cx).unwrap_or_else(|| p.panel_name(cx).into())
            ),
            None => "More actions".to_owned(),
        };
        let focus = group.active_panel().map(|p| p.focus_handle(cx));
        // It fills the window with the panel; "Zoom In" also names a browser tab's page zoom (#157).
        let zoom_label = if zoomed {
            "Restore Panel"
        } else {
            "Maximize Panel"
        };
        let zoom = match (zoomed, toolbar_zoom) {
            (true, _) => Some(("zoom-out", SkyeIcon::Collapse)),
            (false, true) => Some(("zoom-in", SkyeIcon::Expand)),
            (false, false) => None,
        };
        h_flex()
            .gap_1()
            .occlude()
            .when_some(zoom, |d, (id, icon)| {
                let group = group.clone();
                d.child(
                    tool_button(id, icon, cx)
                        .tooltip_with_action(zoom_label, &ToggleZoom, None)
                        .selected(zoomed)
                        .debug_selector(|| "dock-tab-bar-zoom-control".into())
                        .on_click(move |_, window, cx| group.toggle_zoom(window, cx)),
                )
            })
            .child(
                tool_button("menu", SkyeIcon::Ellipsis, cx)
                    .accessibility_label(menu_name)
                    .debug_selector(|| "dock-tab-bar-menu".into())
                    .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, cx| {
                        let menu = match &panel {
                            Some(p) => p.dropdown_menu(menu, window, cx),
                            None => menu,
                        };
                        // Sent from the shown panel, so a panel's own handler (an unsaved preview) runs first.
                        let send = |action: &'static dyn gpui::Action| {
                            let focus = focus.clone();
                            move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                                if let Some(f) = &focus {
                                    f.dispatch_action(action, window, cx);
                                }
                            }
                        };
                        let menu = menu.separator().item(
                            PopupMenuItem::new(zoom_label)
                                .disabled(!menu_zoom)
                                .on_click(send(&ToggleZoom)),
                        );
                        if closable {
                            menu.separator()
                                .item(PopupMenuItem::new("Close").on_click(send(&ClosePanel)))
                        } else {
                            menu
                        }
                    }),
            )
    }

    /// A group of one panel: its title, the panel's suffix and the toolbar.
    fn title_bar(
        &self,
        group: &TabGroupContext,
        ix: usize,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let panel = &group.panels()[ix];
        let suffix = panel.title_suffix(window, cx);
        // No tab names a lone panel, so its title is a named group (the panel's title adds no node of its own, #106).
        // A group, not a label: a terminal's title holds buttons, which a static text would hide.
        let name = panel
            .tab_name(cx)
            .unwrap_or_else(|| panel.panel_name(cx).into());
        h_flex()
            .justify_between()
            .h(px(30.))
            .py_2()
            .pl(rems(0.75))
            .pr(rems(0.5))
            .child(
                div()
                    .id("tab")
                    .role(gpui::accesskit::Role::Group)
                    .aria_label(name)
                    .flex_1()
                    .min_w_16()
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .child(panel.title(window, cx)),
            )
            .children(suffix)
            .child(
                h_flex()
                    .flex_shrink_0()
                    .ml(rems(0.25))
                    .gap_1()
                    .child(self.toolbar(group, cx)),
            )
            .into_any_element()
    }

    /// A group of several panels: a scrolling row of tabs, then the panel's suffix and the toolbar.
    fn tab_bar(&self, group: &TabGroupContext, window: &mut Window, cx: &mut App) -> AnyElement {
        let collapsed = group.is_collapsed();
        let active_ix = group.active_ix();
        if self.last_active.replace(Some(active_ix)) != Some(active_ix) {
            self.scroll.scroll_to_item(active_ix);
        }
        let shown = (!collapsed).then_some(active_ix);
        let list = TabList::new(
            ("dock-tabs", group.placement() as usize),
            group.panels().len(),
            shown,
            window,
            cx,
        );
        let tabs: Vec<AnyElement> = (0..group.panels().len())
            .map(|ix| self.tab(&list, group, ix, shown == Some(ix), window, cx))
            .collect();
        let suffix = (!collapsed).then(|| {
            let panel_suffix = group
                .active_panel()
                .and_then(|p| p.title_suffix(window, cx));
            let toolbar = self.toolbar(group, cx);
            let theme = cx.theme();
            h_flex()
                .items_center()
                .top_0()
                .border_l_1()
                .border_b_1()
                .h_full()
                .border_color(theme.border)
                .bg(theme.tab_bar)
                .px_2()
                .gap_1()
                .children(panel_suffix)
                .child(toolbar)
        });
        let theme = cx.theme();
        // #179: a fade over each edge that hides tabs. Visual only: no id, role or listener, so the tree keeps every
        // tab and the mouse reaches them. The offset is the last layout's; a scroll set during layout (a new active
        // tab, a resize) is seen at paint, which asks for one more frame.
        let (left, right) = edge_fades(&self.scroll);
        let placement = group.placement();
        let (scroll, view, bar) = (self.scroll.clone(), window.current_view(), theme.tab_bar);
        let fade = |side: &'static str, width: Pixels, at_left: bool| {
            let (from, to) = if at_left { (1., 0.) } else { (0., 1.) };
            (width > px(0.)).then(|| {
                div()
                    .debug_selector(move || format!("dock-tabs-fade-{side}-{placement:?}"))
                    .absolute()
                    .top_0()
                    // Leaves the bar's bottom border whole.
                    .h(TAB_H - px(1.))
                    .w(width)
                    .map(|d| if at_left { d.left_0() } else { d.right_0() })
                    .bg(gpui::linear_gradient(
                        90.,
                        gpui::linear_color_stop(bar.opacity(from), 0.),
                        gpui::linear_color_stop(bar.opacity(to), 1.),
                    ))
            })
        };
        let fades_check = gpui::canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let (l, r) = edge_fades(&scroll);
                // Within a hair: a sub-pixel wobble must not ask for a frame every frame.
                if (l - left).abs() > px(0.01) || (r - right).abs() > px(0.01) {
                    window.on_next_frame(move |_, cx| cx.notify(view));
                }
            },
        )
        .absolute()
        .size_0();
        // Room after the tabs: what the tabs, capped at their own widths, leave (#104).
        let empty = div()
            .id("tab-bar-empty-space")
            .h_full()
            .flex_grow(1.)
            .flex_basis(px(0.))
            .min_w_0();
        list.root(div().id("tab-bar"))
            .group("tab-bar")
            .relative()
            .flex()
            .flex_row()
            .items_center()
            .bg(theme.tab_bar)
            .text_color(theme.tab_foreground)
            .child(
                div()
                    .id("border-b")
                    .absolute()
                    .left_0()
                    .bottom_0()
                    .size_full()
                    .border_b_1()
                    .border_color(theme.border),
            )
            .child(
                h_flex()
                    .id("tabs")
                    .debug_selector(move || format!("dock-tabs-strip-{placement:?}"))
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .overflow_x_hidden()
                    .child(
                        h_flex()
                            .id("tabs-inner")
                            .flex_1()
                            .relative()
                            .overflow_x_scroll()
                            .restrict_scroll_to_axis()
                            .track_scroll(&self.scroll)
                            .children(tabs)
                            .when(suffix.is_some(), |d| d.child(empty)),
                    )
                    .child(SidewaysWheel::new(&self.scroll))
                    .children(fade("left", left, true))
                    .children(fade("right", right, false))
                    .child(fades_check),
            )
            .children(suffix)
            .into_any_element()
    }

    fn tab(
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

impl TabGroupRenderer for Tabs {
    fn frame(&self, group: &TabGroupContext, _: &mut Window, cx: &mut App) -> Stateful<Div> {
        let control = zoom_control(group, cx);
        div()
            // One id per group: they share parents, and a shared id would share the "…" menu's state.
            .id(("tab-panel", group.placement() as usize))
            .bg(cx.theme().background)
            // A collapsed group is a strip with no content to act on.
            .when(!group.is_collapsed(), |d| {
                let (zoom, close) = (group.clone(), group.clone());
                d.on_action(move |_: &ToggleZoom, window, cx| {
                    // A panel that offers no control isn't zoomed in by the action either; zooming out always works.
                    if zoom.is_zoomed() || control.is_some() {
                        zoom.toggle_zoom(window, cx);
                    }
                })
                .on_action(move |_: &ClosePanel, window, cx| {
                    if let Some(panel) = close.active_panel() {
                        close.close(panel.panel_id(cx), window, cx);
                    }
                })
            })
    }

    fn content_frame(&self, group: &TabGroupContext, _: &mut Window, _: &mut App) -> Stateful<Div> {
        div()
            .id("active-panel")
            .when(group.panels().len() > 1, |d| d.pt_2())
    }

    fn render_tab_bar(
        &self,
        group: &TabGroupContext,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        match group.panels() {
            [] => Empty.into_any_element(),
            [panel] if !panel.title_bar(cx) => Empty.into_any_element(),
            [_] => self.title_bar(group, 0, window, cx),
            _ => self.tab_bar(group, window, cx),
        }
    }

    fn render_active_panel(
        &self,
        panel: AnyView,
        group: &TabGroupContext,
        window: &mut Window,
        _: &mut App,
    ) -> AnyElement {
        if group.is_collapsed() {
            return Empty.into_any_element();
        }
        div()
            .id("tab-content")
            .overflow_y_scroll()
            .a11y_scroll_area()
            .overflow_x_hidden()
            .flex_1()
            .child(crate::cached_view(
                panel,
                StyleRefinement::default().absolute().size_full(),
                window,
            ))
            .into_any_element()
    }
}
