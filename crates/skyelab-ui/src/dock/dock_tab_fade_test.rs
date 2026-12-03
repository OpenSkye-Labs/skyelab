//! #179: a dock tab strip that scrolls fades each edge that hides tabs (T3's scroll fade), and draws no fade on an
//! edge with nothing past it or on a strip whose tabs fit.

use super::{BasePanel, DockArea, DockLayout, DockPlacement, Panel, PanelId, Skin, panel_handle};
use gpui::{
    App, AppContext as _, Bounds, Context, Entity, FocusHandle, Focusable, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, px, size,
};

pub(super) struct Tab {
    name: &'static str,
    focus: FocusHandle,
}

impl Focusable for Tab {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Tab {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().track_focus(&self.focus).child(self.name)
    }
}

impl BasePanel for Tab {
    fn panel_name(&self) -> &'static str {
        self.name
    }
    // `dock_tab_close_test`: a panel named "Doc …" stands for one the user may close.
    fn closable(&self, _: &App) -> bool {
        self.name.starts_with("Doc")
    }
}

impl Panel for Tab {
    // A label tests can read back as drawn (`dock_tab_close_test`'s whole title).
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        crate::shown_text::label(format!("tab-title:{}", self.name), self.name)
    }
    fn title_bar(&self, _: &App) -> bool {
        self.name != "Center"
    }
    // `dock_tab_menu_id_test`: a panel named "Menu …" stands for one the app opens a tab menu on.
    fn tab_menu(&self, _: &App) -> bool {
        self.name.starts_with("Menu")
    }
}

struct Host(Entity<DockArea>);

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.0.clone())
    }
}

pub(super) const FIVE: [&str; 5] = [
    "Alpha one",
    "Bravo two",
    "Charlie three",
    "Delta four",
    "Echo five",
];

pub(super) fn tab(name: &'static str, vcx: &mut VisualTestContext) -> Entity<Tab> {
    vcx.update(|_, cx| {
        cx.new(|cx| Tab {
            name,
            focus: cx.focus_handle(),
        })
    })
}

/// A right dock `width` wide holding `names` as tabs; returns the area, its tabs' ids and the window.
pub(super) fn strip<'a>(
    cx: &'a mut TestAppContext,
    names: &[&'static str],
    width: Pixels,
) -> (Entity<DockArea>, Vec<PanelId>, &'a mut VisualTestContext) {
    crate::button_test::setup(cx);
    let mut built = None;
    let (_, vcx) = cx.add_window_view(|window, cx| {
        window.set_rem_size(crate::ActiveTheme::theme(&**cx).font_size);
        let area = cx.new(|cx| DockArea::new("tab-fade", window, cx).with_renderer(Skin::new(cx)));
        built = Some(area.clone());
        Host(area)
    });
    let area = built.expect("built");
    vcx.simulate_resize(size(px(1200.), px(800.)));
    let center = tab("Center", vcx);
    let panels: Vec<_> = names.iter().map(|n| tab(n, vcx)).collect();
    let ids = panels
        .iter()
        .map(|p| PanelId::from(p.entity_id()))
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
        area.set_dock(DockPlacement::Right, layout, window, cx);
        area.set_dock_size(DockPlacement::Right, width, window, cx);
        if !area.is_dock_open(DockPlacement::Right) {
            area.toggle_dock(DockPlacement::Right, window, cx);
        }
    });
    vcx.run_until_parked();
    (area, ids, vcx)
}

/// Shows tab `id` and lets the strip scroll to it (a frame to lay out, one to apply the scroll).
pub(super) fn select(area: &Entity<DockArea>, id: PanelId, vcx: &mut VisualTestContext) {
    area.update_in(vcx, |area, window, cx| area.select_panel(id, window, cx));
    for _ in 0..2 {
        vcx.update(|window, _| window.refresh());
        vcx.run_until_parked();
    }
}

pub(super) fn strip_bounds(vcx: &mut VisualTestContext) -> Bounds<Pixels> {
    vcx.debug_bounds("dock-tabs-strip-Right")
        .expect("the tab strip's scrolling box")
}

/// Whether tabs lie past the strip's left and right edges.
fn hidden(vcx: &mut VisualTestContext, count: usize) -> (bool, bool) {
    let strip = strip_bounds(vcx);
    let tabs: Vec<_> = (0..count)
        .filter_map(|ix| vcx.debug_bounds(Box::leak(format!("dock-tab-{ix}").into_boxed_str())))
        .collect();
    assert_eq!(tabs.len(), count, "precondition: every tab is laid out");
    (
        tabs.iter().any(|t| t.left() < strip.left() - px(0.5)),
        tabs.iter().any(|t| t.right() > strip.right() + px(0.5)),
    )
}

fn assert_fades(vcx: &mut VisualTestContext, count: usize, when: &str) -> (bool, bool) {
    let (left, right) = hidden(vcx, count);
    let strip = strip_bounds(vcx);
    for (side, hides) in [("left", left), ("right", right)] {
        let fade = vcx.debug_bounds(Box::leak(
            format!("dock-tabs-fade-{side}-Right").into_boxed_str(),
        ));
        match (hides, fade) {
            (true, None) => {
                panic!("NO_FADE: {when}, tabs hide past the {side} edge but it has no fade")
            }
            (false, Some(f)) => {
                panic!("STRAY_FADE: {when}, nothing hides past the {side} edge, yet it fades {f:?}")
            }
            (true, Some(f)) => {
                assert!(
                    f.left() >= strip.left() - px(0.5) && f.right() <= strip.right() + px(0.5),
                    "FADE_OUTSIDE: {when}, the {side} fade {f:?} leaves the strip {strip:?}"
                );
                assert!(
                    f.size.width > px(0.),
                    "FADE_EMPTY: {when}, the {side} fade is 0 px"
                );
                let at_edge = match side {
                    "left" => (f.left() - strip.left()).abs() < px(0.5),
                    _ => (f.right() - strip.right()).abs() < px(0.5),
                };
                assert!(
                    at_edge,
                    "FADE_MISPLACED: {when}, the {side} fade {f:?} isn't at {strip:?}'s edge"
                );
            }
            (false, None) => {}
        }
    }
    (left, right)
}

#[gpui::test]
fn a_scrolled_tab_strip_fades_each_edge_that_hides_tabs(cx: &mut TestAppContext) {
    let (area, ids, vcx) = strip(cx, &FIVE, px(220.));
    select(&area, ids[0], vcx);
    let first = assert_fades(vcx, ids.len(), "first tab shown");
    assert_eq!(
        first,
        (false, true),
        "precondition: five tabs overflow a 220 px strip to the right"
    );
    select(&area, ids[4], vcx);
    let last = assert_fades(vcx, ids.len(), "last tab shown");
    assert_eq!(
        last,
        (true, false),
        "precondition: the strip scrolled to its end"
    );
    select(&area, ids[2], vcx);
    assert_fades(vcx, ids.len(), "middle tab shown");
}

#[gpui::test]
fn a_tab_strip_that_fits_draws_no_fade(cx: &mut TestAppContext) {
    let (_, ids, vcx) = strip(cx, &["Files", "Changes"], px(400.));
    assert_eq!(
        assert_fades(vcx, ids.len(), "two tabs that fit"),
        (false, false)
    );
}
