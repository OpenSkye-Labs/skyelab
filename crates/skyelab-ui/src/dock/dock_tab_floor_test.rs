//! #188 item 2: four tabs in the tools panel at its default width (~291 px) stay readable: a tab never shrinks below
//! a floor that keeps "Changes" whole and five letters of a longer title, and the strip scrolls the rest (#179)
//! instead of cutting every title to "Ch…s".

use super::{BasePanel, DockArea, DockLayout, DockPlacement, Panel, Skin, panel_handle};
use gpui::{
    App, AppContext as _, Context, FocusHandle, Focusable, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, StyledText, TestAppContext, TextLayout, Window, div,
    px, size,
};
use std::{cell::RefCell, rc::Rc};

const TABS: [&str; 4] = ["Side chat", "Side chat 2", "Changes", "Files"];

struct Tab {
    name: &'static str,
    focus: FocusHandle,
    shown: Rc<RefCell<Vec<TextLayout>>>,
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
        let text = StyledText::new(self.name);
        self.shown.borrow_mut().push(text.layout().clone());
        text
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

#[gpui::test]
fn four_tabs_in_the_tools_panel_keep_readable_titles_and_scroll(cx: &mut TestAppContext) {
    crate::button_test::setup(cx);
    let mut built = None;
    let (_, vcx) = cx.add_window_view(|window, cx| {
        window.set_rem_size(crate::ActiveTheme::theme(&**cx).font_size);
        let area = cx.new(|cx| DockArea::new("tab-floor", window, cx).with_renderer(Skin::new(cx)));
        built = Some(area.clone());
        Host(area)
    });
    let area = built.expect("built");
    vcx.simulate_resize(size(px(1200.), px(800.)));
    let shown: Vec<Rc<RefCell<Vec<TextLayout>>>> = TABS.iter().map(|_| Rc::default()).collect();
    let tab = |name: &'static str,
               shown: Rc<RefCell<Vec<TextLayout>>>,
               vcx: &mut gpui::VisualTestContext| {
        vcx.update(|_, cx| {
            cx.new(|cx| Tab {
                name,
                focus: cx.focus_handle(),
                shown,
            })
        })
    };
    let center = tab("Center", Rc::default(), vcx);
    let panels: Vec<_> = TABS
        .iter()
        .zip(&shown)
        .map(|(n, s)| tab(n, s.clone(), vcx))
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
        area.set_dock_size(DockPlacement::Right, px(291.), window, cx);
        if !area.is_dock_open(DockPlacement::Right) {
            area.toggle_dock(DockPlacement::Right, window, cx);
        }
    });
    vcx.run_until_parked();
    for s in &shown {
        s.borrow_mut().clear();
    }
    vcx.update(|window, cx| window.draw(cx).clear(cx));
    for (name, s) in TABS.iter().zip(&shown) {
        let drawn = s
            .borrow()
            .iter()
            .filter_map(|l| {
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| l.text())).ok()
            })
            // The drawn title is the cut one; the tab also measures its whole title for its natural width.
            .min_by_key(|t| t.chars().count())
            .unwrap_or_default();
        let letters = drawn.chars().filter(|c| *c != '…').count();
        assert!(
            letters >= 5.min(name.len()),
            "{name} drew {drawn:?}: too short to read"
        );
        if *name == "Changes" {
            assert_eq!(drawn, "Changes", "a seven-letter title stays whole");
        }
    }
    let strip = vcx
        .debug_bounds("dock-tabs-strip-Right")
        .expect("the strip");
    let last = vcx.debug_bounds("dock-tab-3").expect("the last tab");
    assert!(
        last.right() > strip.right(),
        "the strip scrolls the rest: last tab {last:?}, strip {strip:?}"
    );
}
