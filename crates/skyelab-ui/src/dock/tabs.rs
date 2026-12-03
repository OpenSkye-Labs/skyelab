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
    StyleRefinement, Styled as _, Window, div, prelude::FluentBuilder as _, px, rems,
};
use std::{cell::Cell, rc::Rc};

/// A tab's height, and its label box's (one pixel under the bar's bottom border).
pub(super) const TAB_H: Pixels = px(32.);
pub(super) const TAB_INNER_H: Pixels = px(30.);
pub(super) const TAB_PAD_X: Pixels = px(12.);
/// How much of a title a tab keeps when the strip is short of room (a word like "Changes" whole, or "Side c…t 2";
/// #104, #188): past that the strip scrolls (#179). A title narrower than this keeps its whole width.
pub(super) const TAB_TITLE_FLOOR: Pixels = px(80.);
/// The floating sheet's own close button; the backdrop is "Close tools panel", so a second button doesn't repeat it.
const SHEET_CLOSE_LABEL: &str = "Close panel";

/// The toolbar's ghost button at the old kit's extra-small size (1.25 rem, a 0.75 rem icon, the theme's radius),
/// so the tab bar keeps its look: smaller than our smallest `Size`.
fn tool_button(id: &'static str, icon: SkyeIcon, cx: &App) -> Button {
    Button::new(id)
        .ghost()
        .xsmall()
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
    pub(super) scroll: ScrollHandle,
    /// The shown tab the last frame drew: a change scrolls the new one into view.
    last_active: Rc<Cell<Option<usize>>>,
    /// The tab that had the focus last frame: a focus move along the strip scrolls the new one into view (#190).
    last_focused: Rc<Cell<Option<usize>>>,
    /// The strip's width at the last paint: a resize scrolls the shown tab back into view (#201).
    last_width: Rc<Cell<Pixels>>,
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
        // Besides Esc, a sheet closes only from its backdrop, outside its focus trap: this item is in the Tab walk.
        let sheet_close = group.sheet_close().cloned().map(|n| (n, group.clone()));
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
        // Floating, the sheet covers the page header's toggle: it needs a close of its own, as T3's sheet (#251).
        let close = sheet_close.as_ref().map(|(_, group)| {
            let group = group.clone();
            tool_button("sheet-close", SkyeIcon::X, cx)
                .tooltip(SHEET_CLOSE_LABEL)
                .accessibility_label(SHEET_CLOSE_LABEL)
                .debug_selector(|| "dock-sheet-close".into())
                .on_click(move |_, window, cx| group.close_sheet(window, cx))
        });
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
                        let menu = if closable {
                            menu.separator()
                                .item(PopupMenuItem::new("Close").on_click(send(&ClosePanel)))
                        } else {
                            menu
                        };
                        match &sheet_close {
                            Some((name, group)) => {
                                let group = group.clone();
                                menu.separator().item(
                                    PopupMenuItem::new(name.clone()).on_click(
                                        move |_, window, cx| group.close_sheet(window, cx),
                                    ),
                                )
                            }
                            None => menu,
                        }
                    }),
            )
            .children(close)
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
        let focused = (0..group.panels().len())
            .find(|&ix| list.handle(ix).is_some_and(|h| h.is_focused(window)));
        if self.last_focused.replace(focused) != focused
            && let Some(ix) = focused
        {
            self.scroll.scroll_to_item(ix);
        }
        if let Some(tab) = shown
            .filter(|_| group.wants_tab_focus())
            .and_then(|ix| list.handle(ix))
        {
            let group = group.clone();
            // After this draw, which renders the tab the handle belongs to.
            window.defer(cx, move |window, cx| {
                window.focus(&tab, cx);
                group.tab_focused(cx);
            });
        }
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
        // #179: a fade over each edge that hides tabs, reaching past the edge tab's padding (#186).
        let (left, right, fades_check) =
            crate::edge_fade::edge_fades(&self.scroll, TAB_PAD_X, theme.tab_bar, window);
        let placement = group.placement();
        // A resize scrolls the shown tab in, as picking it does: narrowing left the active tab cut (#201).
        let resized = {
            let (scroll, width, view) = (
                self.scroll.clone(),
                self.last_width.clone(),
                window.current_view(),
            );
            gpui::canvas(
                move |bounds, _, cx| {
                    let old = width.replace(bounds.size.width);
                    // Not the first paint: picking the tab already scrolled it in.
                    if let Some(tab) = shown
                        && old > px(0.)
                        && (old - bounds.size.width).abs() > px(0.5)
                    {
                        scroll.scroll_to_item(tab);
                        // Deferred: a notify sent mid-draw can be lost (docs/gpui/fitting.md).
                        cx.defer(move |cx| cx.notify(view));
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full()
        };
        let fade = |side: &'static str, fade: Option<Div>| {
            fade.map(|d| {
                d.debug_selector(move || format!("dock-tabs-fade-{side}-{placement:?}"))
                    // Leaves the bar's bottom border whole.
                    .h(TAB_H - px(1.))
            })
        };
        // Room after the tabs: what the tabs, capped at their own widths, leave (#104).
        let empty = div()
            .id("tab-bar-empty-space")
            .h_full()
            .flex_grow(1.)
            .flex_basis(px(0.))
            .min_w_0();
        list.root(
            div()
                .id("tab-bar")
                // A named list (#201: an unnamed `tablist`): the app's tools panel is the right one.
                .aria_label(match placement {
                    super::DockPlacement::Right => "Right panel tabs",
                    super::DockPlacement::Left => "Left panel tabs",
                    super::DockPlacement::Bottom => "Bottom panel tabs",
                    super::DockPlacement::Center => "Center tabs",
                }),
        )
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
                .child(resized)
                .child(SidewaysWheel::new(&self.scroll))
                .children(fade("left", left))
                .children(fade("right", right))
                .child(fades_check),
        )
        .children(suffix)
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
        if group.wants_tab_focus() && group.panels().len() < 2 {
            // No strip to focus: the panel keeps the keys (its focused root names itself, #185).
            let group = group.clone();
            window.defer(cx, move |_, cx| group.tab_focused(cx));
        }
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
