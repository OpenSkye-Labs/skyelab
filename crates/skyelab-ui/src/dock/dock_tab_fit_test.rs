//! #104: a tab strip a little too narrow for its tabs' full titles fits them by shrinking the longer titles (cut with
//! an ellipsis), never below a readable floor, instead of clipping the last tab mid-word at the strip's edge.

use super::{BasePanel, DockArea, DockLayout, DockPlacement, Panel, Skin, panel_handle};
use gpui::{
    App, AppContext as _, Context, FocusHandle, Focusable, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, Render, Styled as _, TestAppContext, VisualTestContext, Window,
    div, px, size,
};

/// A `+`, then three titles longer than a tab's floor (#104; since #188 a title of up to about ten letters never
/// shrinks, so the strip scrolls instead).
const TABS: [&str; 4] = [
    "+",
    "Files in the project",
    "Search results",
    "Changes in the parser",
];
/// A shrunk tab keeps this much of its title box (its whole title when that is narrower), plus its padding.
const FLOOR: Pixels = px(80. + 24.);

struct Tab {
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
    fn closable(&self, _: &App) -> bool {
        false
    }
}

impl Panel for Tab {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.name
    }
    fn title_bar(&self, _: &App) -> bool {
        self.name != "Center"
    }
}

struct Host(gpui::Entity<DockArea>);

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.0.clone())
    }
}

fn tab_widths(vcx: &mut VisualTestContext) -> Vec<(Pixels, Pixels)> {
    widths(vcx, TABS.len())
}

fn widths(vcx: &mut VisualTestContext, n: usize) -> Vec<(Pixels, Pixels)> {
    (0..n)
        .map(|ix| {
            let b = vcx
                .debug_bounds(Box::leak(format!("dock-tab-{ix}").into_boxed_str()))
                .unwrap_or_else(|| panic!("tab {ix} not drawn"));
            (b.size.width, b.right())
        })
        .collect()
}

/// A window whose right dock holds `names` as tabs, `width` wide.
fn strip<'a>(
    cx: &'a mut TestAppContext,
    names: &[&'static str],
    width: Pixels,
) -> (gpui::Entity<DockArea>, &'a mut VisualTestContext) {
    crate::button_test::setup(cx);
    let mut built = None;
    let (_, vcx) = cx.add_window_view(|window, cx| {
        window.set_rem_size(crate::ActiveTheme::theme(&**cx).font_size);
        let area = cx.new(|cx| DockArea::new("tab-fit", window, cx).with_renderer(Skin::new(cx)));
        built = Some(area.clone());
        Host(area)
    });
    let area = built.expect("built");
    vcx.simulate_resize(size(px(1200.), px(800.)));
    let tab = |name: &'static str, vcx: &mut VisualTestContext| {
        vcx.update(|_, cx| {
            cx.new(|cx| Tab {
                name,
                focus: cx.focus_handle(),
            })
        })
    };
    let center = tab("Center", vcx);
    let panels: Vec<_> = names.iter().map(|n| tab(n, vcx)).collect();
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
    (area, vcx)
}

#[gpui::test]
fn tabs_shrink_to_a_readable_floor_before_the_strip_clips_one(cx: &mut TestAppContext) {
    let (area, vcx) = strip(cx, &TABS, px(600.));
    let natural = tab_widths(vcx);

    // Too narrow for the full titles, wide enough for their floors.
    area.update_in(vcx, |area, window, cx| {
        area.set_dock_size(DockPlacement::Right, px(420.), window, cx)
    });
    vcx.run_until_parked();
    let menu = vcx
        .debug_bounds("dock-tab-bar-menu")
        .expect("the tab bar's menu button");
    let narrow = tab_widths(vcx);
    let total: Pixels = natural.iter().map(|(w, _)| *w).sum();
    assert!(
        total > menu.left() - narrow[0].1 + narrow[0].0,
        "precondition: the full titles {natural:?} don't fit the narrow strip {menu:?} {narrow:?}"
    );
    for (ix, ((full, _), (w, right))) in natural.iter().zip(&narrow).enumerate() {
        assert!(
            *right <= menu.left(),
            "CLIPPED: tab {} ends at {right:?}, past the strip ({menu:?})",
            TABS[ix]
        );
        let floor = (*full).min(FLOOR);
        assert!(
            *w + px(0.5) >= floor,
            "UNDER_FLOOR: tab {} is {w:?}, its floor {floor:?}",
            TABS[ix]
        );
    }
}

/// #104 (T3's tabs keep their own width; a long title gives way, not its neighbours): a short tab beside a long one
/// keeps its whole title when the strip is crowded.
#[gpui::test]
fn a_long_title_gives_way_before_a_short_tab_is_cut(cx: &mut TestAppContext) {
    const NAMES: [&str; 4] = [
        "+",
        "Changes",
        "a-long-terminal-title-that-runs-on-and-on",
        "Side chat",
    ];
    let (area, vcx) = strip(cx, &NAMES, px(900.));
    let natural = widths(vcx, NAMES.len());
    area.update_in(vcx, |area, window, cx| {
        area.set_dock_size(DockPlacement::Right, px(360.), window, cx)
    });
    vcx.run_until_parked();
    let narrow = widths(vcx, NAMES.len());
    assert!(
        narrow[2].0 + px(1.) < natural[2].0,
        "precondition: the long title is cut"
    );
    for ix in [1, 3] {
        assert!(
            narrow[ix].0 + px(0.5) >= natural[ix].0,
            "SHORT_TAB_CUT: {} is {:?} of its {:?}",
            NAMES[ix],
            narrow[ix].0,
            natural[ix].0
        );
    }
}
