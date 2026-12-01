//! #104: a dock tab narrowed below its title's width cuts the title with an ellipsis ("Ch…s"), not mid-glyph.

use super::{BasePanel, DockArea, DockLayout, DockPlacement, Panel, Skin, panel_handle};
use gpui::{
    App, AppContext as _, Context, FocusHandle, Focusable, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, StyledText, TestAppContext, TextLayout, Window, div,
    px, size,
};
use std::{cell::RefCell, rc::Rc};

// The last title is longer than a tab's floor (#188), so the narrow strip cuts it.
const TABS: [&str; 4] = ["+", "Files", "Search", "Changes in the parser"];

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
fn a_shrunk_tab_cuts_its_title_with_an_ellipsis(cx: &mut TestAppContext) {
    crate::button_test::setup(cx);
    let mut built = None;
    let (_, vcx) = cx.add_window_view(|window, cx| {
        window.set_rem_size(crate::ActiveTheme::theme(&**cx).font_size);
        let area =
            cx.new(|cx| DockArea::new("tab-ellipsis", window, cx).with_renderer(Skin::new(cx)));
        built = Some(area.clone());
        Host(area)
    });
    let area = built.expect("built");
    vcx.simulate_resize(size(px(1200.), px(800.)));
    let changes: Rc<RefCell<Vec<TextLayout>>> = Rc::default();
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
        .map(|n| {
            let shown = if *n == "Changes in the parser" {
                changes.clone()
            } else {
                Rc::default()
            };
            tab(n, shown, vcx)
        })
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
        area.set_dock_size(DockPlacement::Right, px(600.), window, cx);
        if !area.is_dock_open(DockPlacement::Right) {
            area.toggle_dock(DockPlacement::Right, window, cx);
        }
    });
    vcx.run_until_parked();
    let natural = vcx
        .debug_bounds("dock-tab-3")
        .expect("Changes tab")
        .size
        .width;
    area.update_in(vcx, |area, window, cx| {
        area.set_dock_size(DockPlacement::Right, px(260.), window, cx)
    });
    vcx.run_until_parked();
    let narrow = vcx
        .debug_bounds("dock-tab-3")
        .expect("Changes tab")
        .size
        .width;
    assert!(
        narrow + px(1.) < natural,
        "precondition: the Changes tab shrank ({natural:?} -> {narrow:?})"
    );
    let texts: Vec<String> = changes
        .borrow()
        .iter()
        .filter_map(|l| std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| l.text())).ok())
        .collect();
    assert!(
        texts.iter().any(|t| t.contains('…')),
        "NOT_ELLIPSIZED: the Changes tab shrank from {natural:?} to {narrow:?}, its title drew {texts:?}"
    );
}

/// A title holding a view of its own (the terminal's rename field) is built twice a frame, once only to measure it:
/// the view still draws and keeps its focus.
struct Field {
    focus: FocusHandle,
    draws: Rc<RefCell<usize>>,
}

impl Render for Field {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        *self.draws.borrow_mut() += 1;
        div()
            .id("field")
            .track_focus(&self.focus)
            .child("rename me")
    }
}

struct Renaming {
    name: &'static str,
    focus: FocusHandle,
    field: gpui::Entity<Field>,
}

impl Focusable for Renaming {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Renaming {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().track_focus(&self.focus).child(self.name)
    }
}

impl BasePanel for Renaming {
    fn panel_name(&self) -> &'static str {
        self.name
    }
    fn closable(&self, _: &App) -> bool {
        false
    }
}

impl Panel for Renaming {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(self.field.clone())
    }
    fn title_bar(&self, _: &App) -> bool {
        self.name != "Center"
    }
}

#[gpui::test]
fn a_title_holding_a_focused_view_keeps_its_focus(cx: &mut TestAppContext) {
    crate::button_test::setup(cx);
    let mut built = None;
    let (_, vcx) = cx.add_window_view(|window, cx| {
        window.set_rem_size(crate::ActiveTheme::theme(&**cx).font_size);
        let area = cx.new(|cx| DockArea::new("tab-field", window, cx).with_renderer(Skin::new(cx)));
        built = Some(area.clone());
        Host(area)
    });
    let area = built.expect("built");
    let draws: Rc<RefCell<usize>> = Rc::default();
    let field = vcx.update(|_, cx| {
        cx.new(|cx| Field {
            focus: cx.focus_handle(),
            draws: draws.clone(),
        })
    });
    let panel = |name: &'static str, vcx: &mut gpui::VisualTestContext| {
        let field = field.clone();
        vcx.update(|_, cx| {
            cx.new(|cx| Renaming {
                name,
                focus: cx.focus_handle(),
                field,
            })
        })
    };
    let (center, a, b) = (panel("Center", vcx), panel("A", vcx), panel("B", vcx));
    area.update_in(vcx, |area, window, cx| {
        area.set_center(
            DockLayout::tabs().panel_view(panel_handle(center), cx),
            window,
            cx,
        );
        let layout = DockLayout::tabs()
            .panel_view(panel_handle(a), cx)
            .panel_view(panel_handle(b), cx);
        area.set_dock(DockPlacement::Right, layout, window, cx);
        if !area.is_dock_open(DockPlacement::Right) {
            area.toggle_dock(DockPlacement::Right, window, cx);
        }
    });
    vcx.run_until_parked();
    let focus = field.read_with(vcx, |f, _| f.focus.clone());
    vcx.update(|window, cx| window.focus(&focus, cx));
    vcx.run_until_parked();
    *draws.borrow_mut() = 0;
    vcx.update(|window, _| window.refresh());
    vcx.run_until_parked();
    assert!(
        vcx.update(|window, _| focus.is_focused(window)),
        "FOCUS_LOST"
    );
    assert!(*draws.borrow() > 0, "precondition: the titles were drawn");
}
