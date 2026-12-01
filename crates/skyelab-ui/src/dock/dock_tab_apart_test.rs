//! #174: a narrow strip shrinks its tabs to the #104 floor. Tabs whose titles differ only at the end ("Side chat" /
//! "Side chat 2", "Terminal 2" / "Terminal 3") must still draw different text there, and keep their whole titles as
//! accessible names. Every dock tab gets this, so a new numbered tab kind is covered without a test of its own.

use super::{BasePanel, DockArea, DockLayout, DockPlacement, Panel, Skin, panel_handle};
use crate::test_support::snapshots;
use gpui::{
    App, AppContext as _, Context, FocusHandle, Focusable, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, Render, Role, Styled as _, StyledText, TestAppContext, TextLayout,
    Window, div, px, size,
};
use std::{cell::RefCell, rc::Rc};

type Shown = Rc<RefCell<Vec<TextLayout>>>;

struct Tab {
    name: &'static str,
    focus: FocusHandle,
    shown: Shown,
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

/// Each tab's drawn title in a right dock `width` wide, and the accessible names of the drawn tabs.
fn drawn(
    cx: &mut TestAppContext,
    names: &[&'static str],
    width: Pixels,
) -> (Vec<String>, Vec<String>) {
    crate::button_test::setup(cx);
    let mut built = None;
    let (_, vcx) = cx.add_window_view(|window, cx| {
        window.set_rem_size(crate::ActiveTheme::theme(&**cx).font_size);
        let area = cx.new(|cx| DockArea::new("tab-apart", window, cx).with_renderer(Skin::new(cx)));
        built = Some(area.clone());
        Host(area)
    });
    let area = built.expect("built");
    vcx.simulate_resize(size(px(1200.), px(800.)));
    let shown: Vec<Shown> = names.iter().map(|_| Shown::default()).collect();
    let tab = |name: &'static str, shown: Shown, vcx: &mut gpui::VisualTestContext| {
        vcx.update(|_, cx| {
            cx.new(|cx| Tab {
                name,
                focus: cx.focus_handle(),
                shown,
            })
        })
    };
    let center = tab("Center", Shown::default(), vcx);
    let panels: Vec<_> = names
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
        area.set_dock_size(DockPlacement::Right, width, window, cx);
        if !area.is_dock_open(DockPlacement::Right) {
            area.toggle_dock(DockPlacement::Right, window, cx);
        }
    });
    vcx.run_until_parked();
    // The tab bar also lays out a copy of each title alone to measure it: the narrowest layout is the drawn one.
    let texts = shown
        .iter()
        .map(|s| {
            s.borrow()
                .iter()
                .filter_map(|l| {
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        let width = l
                            .line_layouts()
                            .iter()
                            .map(|w| w.width())
                            .fold(px(0.), Pixels::max);
                        (l.text(), width)
                    }))
                    .ok()
                })
                .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
                .map(|(t, _)| t)
                .unwrap_or_default()
        })
        .collect();
    let labels = vcx
        .update(|window, _| snapshots(window))
        .into_iter()
        .filter(|s| s.role() == Some(Role::Tab))
        .filter_map(|s| s.label().map(str::to_owned))
        .collect();
    (texts, labels)
}

#[gpui::test]
fn tabs_that_differ_only_at_the_end_draw_apart_when_narrow(cx: &mut TestAppContext) {
    for names in [
        // Longer than a tab's floor (#188), so the narrow strip cuts them.
        [
            "+",
            "Side chat on parsing",
            "Side chat on parsing 2",
            "Files",
        ],
        [
            "+",
            "Terminal: cargo test",
            "Terminal: cargo test 2",
            "Terminal: cargo test 3",
        ],
    ] {
        let (texts, labels) = drawn(cx, &names, px(260.));
        assert!(
            texts.iter().any(|t| t.contains('…')),
            "precondition: the narrow strip cuts a title {texts:?}"
        );
        for (a, ta) in names.iter().zip(&texts) {
            assert!(
                labels.iter().any(|l| l == a),
                "NAME_CUT: no tab named {a:?} in {labels:?}"
            );
            for (b, tb) in names.iter().zip(&texts) {
                assert!(
                    a == b || ta != tb,
                    "SAME_CUT: {a:?} and {b:?} both draw {ta:?} ({texts:?})"
                );
            }
        }
    }
}
