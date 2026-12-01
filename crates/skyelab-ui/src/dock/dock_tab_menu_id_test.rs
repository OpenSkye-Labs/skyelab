//! #168: the tabs of a group where a panel has a tab menu (`Panel::tab_menu`) offer AXShowMenu (a `MENU_ID_PREFIX`
//! accessibility id); other groups' tabs don't, and neither do a closed dock's, which the app attaches no menu to.

use super::dock_tab_fade_test::{FIVE, strip, tab};
use super::{DockArea, DockLayout, DockPlacement, Skin, panel_handle};
use crate::test_support::snapshots;
use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Role, Styled as _,
    TestAppContext, VisualTestContext, Window, div, px, size,
};

/// The shown Tab nodes, and whether each offers the menu.
fn tabs(vcx: &mut VisualTestContext) -> Vec<bool> {
    vcx.update(|window, _| snapshots(window))
        .into_iter()
        .filter(|s| s.role() == Some(Role::Tab) && !s.hidden())
        .map(|s| {
            s.accessibility_id()
                .is_some_and(|id| id.starts_with(crate::MENU_ID_PREFIX))
        })
        .collect()
}

#[gpui::test]
fn a_tab_menu_group_offers_it_on_every_tab(cx: &mut TestAppContext) {
    let (_, _, vcx) = strip(cx, &["Menu one", "Plain two", "Plain three"], px(600.));
    let shown = tabs(vcx);
    assert_eq!(shown.len(), 3, "precondition: three tabs drawn");
    assert!(
        shown.iter().all(|&m| m),
        "a tab of the menu group offers no menu: {shown:?}"
    );
}

#[gpui::test]
fn a_group_without_a_tab_menu_offers_none(cx: &mut TestAppContext) {
    let (_, _, vcx) = strip(cx, &FIVE, px(600.));
    let shown = tabs(vcx);
    assert!(!shown.is_empty(), "precondition: tabs drawn");
    assert!(
        shown.iter().all(|&m| !m),
        "a plain group's tab offers a menu: {shown:?}"
    );
}

struct Host(Entity<DockArea>);

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.0.clone())
    }
}

/// A closed bottom dock still draws its strip of tabs (the app draws its own drawer over the terminal's; any other
/// bottom group shows the kit's). It offers no menu: the app attaches none to a closed dock.
#[gpui::test]
fn a_closed_docks_tabs_offer_none(cx: &mut TestAppContext) {
    crate::button_test::setup(cx);
    let mut built = None;
    let (_, vcx) = cx.add_window_view(|window, cx| {
        window.set_rem_size(crate::ActiveTheme::theme(&**cx).font_size);
        let area = cx.new(|cx| DockArea::new("tab-menu", window, cx).with_renderer(Skin::new(cx)));
        built = Some(area.clone());
        Host(area)
    });
    let area = built.expect("built");
    vcx.simulate_resize(size(px(1200.), px(800.)));
    let center = tab("Center", vcx);
    let panels: Vec<_> = ["Menu one", "Plain two"]
        .iter()
        .map(|n| tab(n, vcx))
        .collect();
    area.update_in(vcx, |area, window, cx| {
        area.set_center(
            DockLayout::tabs().panel_view(panel_handle(center), cx),
            window,
            cx,
        );
        let layout = panels
            .into_iter()
            .fold(DockLayout::tabs(), |l, p| l.panel_view(panel_handle(p), cx));
        area.set_dock(DockPlacement::Bottom, layout, window, cx);
        if area.is_dock_open(DockPlacement::Bottom) {
            area.toggle_dock(DockPlacement::Bottom, window, cx);
        }
    });
    vcx.update(|window, _| window.refresh());
    vcx.run_until_parked();
    let shown = tabs(vcx);
    assert_eq!(
        shown.len(),
        2,
        "precondition: the closed dock draws its two tabs"
    );
    assert!(
        shown.iter().all(|&m| !m),
        "a closed dock's tab offers a menu: {shown:?}"
    );
}
