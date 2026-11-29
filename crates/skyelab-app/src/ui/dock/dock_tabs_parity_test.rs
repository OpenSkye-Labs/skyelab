//! Stage 8f acceptance: our dock tab bar draws, scrolls, reads and takes keys as main's did on gpui-base's `Tabs`,
//! `Tab` and `ScrollableMask` (`dock_tabs_reference_test.rs`, frozen). The same fixture panels are drawn by our engine
//! under each tab bar, at the app's 14 px rem in a 1048x732 window, and every state must match: the `Tab` nodes
//! (label, selected, focused, bounds, visible), the toolbar buttons' bounds and every painted quad.

use super::dock_tabs_reference_test::RefTabs;
use super::{
    BasePanel, DockArea, DockAreaRenderer, DockContext, DockLayout, DockPlacement, Panel,
    PanelControl, Skin, TabGroupRenderer, panel_handle,
};
use crate::debug_renders::take_test_count;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, Modifiers, MouseButton, ParentElement as _, Pixels,
    Point, Render, Role, ScrollDelta, ScrollEvent, Styled as _, TestAppContext, VisualTestContext,
    Window, div, point, prelude::FluentBuilder as _, px, size,
};
use gpui_base::test_support::snapshots;
use std::{cell::Cell, rc::Rc};

const RIGHT: [&str; 8] = ["R0", "R1", "R2", "R3", "R4", "R5", "R6", "R7"];
const BOTTOM: [&str; 25] = [
    "B0", "B1", "B2", "B3", "B4", "B5", "B6", "B7", "B8", "B9", "B10", "B11", "B12", "B13", "B14",
    "B15", "B16", "B17", "B18", "B19", "B20", "B21", "B22", "B23", "B24",
];
const LEFT: [&str; 2] = ["L0", "L1"];

/// Over each dock's tab bar: the right dock (300 px), the bottom dock (200 px high) and the left dock (256 px).
const OVER_RIGHT: Point<Pixels> = point(px(900.), px(16.));
const OVER_BOTTOM: Point<Pixels> = point(px(500.), px(548.));
const OVER_LEFT: Point<Pixels> = point(px(100.), px(16.));

struct Fix {
    name: &'static str,
    focus: FocusHandle,
}

impl Focusable for Fix {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Fix {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let _render = crate::debug_renders::count(self.name);
        div().size_full().track_focus(&self.focus).child(self.name)
    }
}

impl BasePanel for Fix {
    fn panel_name(&self) -> &'static str {
        self.name
    }
    fn closable(&self, _: &App) -> bool {
        false
    }
    fn zoomable(&self, _: &App) -> bool {
        true
    }
}

impl Panel for Fix {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.name
    }
    fn zoom_control(&self, _: &App) -> Option<PanelControl> {
        Some(PanelControl::Both)
    }
    fn title_bar(&self, _: &App) -> bool {
        self.name != "Center"
    }
}

/// Our skin, with main's tab bar instead of ours.
struct RefSkin(Rc<Skin>);

impl DockAreaRenderer for RefSkin {
    fn closed_dock_extent(&self, at: DockPlacement) -> Pixels {
        self.0.closed_dock_extent(at)
    }
    fn render_dock(
        &self,
        dock: &DockContext,
        content: AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        self.0.render_dock(dock, content, window, cx)
    }
    fn tab_group_renderer(&self) -> Rc<dyn TabGroupRenderer> {
        Rc::new(RefTabs::default())
    }
}

/// The area, and an occluding overlay over the whole window when `cover` is set (a context menu's backdrop).
/// `reached` counts the wheel events the bar let through to a vertical scroller above it, which takes a wheel's
/// lines as `gpui::list` does: its listener is registered after the bar's, so in the bubble phase it runs first.
struct Host {
    area: Entity<DockArea>,
    cover: Rc<Cell<bool>>,
    reached: Rc<Cell<usize>>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let reached = self.reached.clone();
        let list_like = gpui::canvas(
            |_, _, _| (),
            move |_, (), window, _| {
                let reached = reached.clone();
                window.on_mouse_event(move |e: &ScrollEvent, phase, _, cx| {
                    if phase.bubble() {
                        reached.set(reached.get() + 1);
                        if matches!(e.delta, ScrollDelta::Lines(l) if l.y != 0.) {
                            cx.stop_propagation();
                        }
                    }
                });
            },
        );
        div()
            .size_full()
            .relative()
            .child(self.area.clone())
            .child(list_like.absolute().size_full())
            .when(self.cover.get(), |d| {
                d.child(
                    div()
                        .id("cover")
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .occlude(),
                )
            })
    }
}

struct Drawn<'a> {
    vcx: &'a mut VisualTestContext,
    area: Entity<DockArea>,
    host: Entity<Host>,
    cover: Rc<Cell<bool>>,
    reached: Rc<Cell<usize>>,
    panels: Vec<(&'static str, Entity<Fix>)>,
}

/// The docks to fill: `(at, panel names, size)`.
type Spec<'s> = &'s [(DockPlacement, &'s [&'static str], f32)];

const ALL: Spec = &[
    (DockPlacement::Right, &RIGHT, 300.),
    (DockPlacement::Bottom, &BOTTOM, 200.),
    (DockPlacement::Left, &LEFT, 256.),
];
const RIGHT_ONLY: Spec = &[(DockPlacement::Right, &RIGHT, 300.)];

fn draw<'a>(reference: bool, spec: Spec, cx: &'a mut TestAppContext) -> Drawn<'a> {
    let (cover, reached) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(0)));
    let mut built = None;
    let (host, vcx) = cx.add_window_view(|window, cx| {
        window.set_rem_size(crate::ui::ActiveTheme::theme(&**cx).font_size);
        let area = cx.new(|cx| {
            let skin = Skin::new(cx);
            let renderer: Rc<dyn DockAreaRenderer> = if reference {
                Rc::new(RefSkin(skin))
            } else {
                skin
            };
            DockArea::new("tabs-parity", window, cx).with_renderer(renderer)
        });
        built = Some(area.clone());
        Host {
            area,
            cover: cover.clone(),
            reached: reached.clone(),
        }
    });
    let area = built.expect("the window view was built");
    vcx.simulate_resize(size(px(1048.), px(732.)));
    let fix = |name: &'static str, vcx: &mut VisualTestContext| {
        vcx.update(|_, cx| {
            cx.new(|cx| Fix {
                name,
                focus: cx.focus_handle(),
            })
        })
    };
    let center = fix("Center", vcx);
    let mut panels = vec![("Center", center.clone())];
    let mut docks = Vec::new();
    for (at, names, s) in spec {
        let ps: Vec<_> = names.iter().map(|n| (*n, fix(n, vcx))).collect();
        panels.extend(ps.iter().cloned());
        docks.push((*at, ps, px(*s)));
    }
    area.update_in(vcx, |area, window, cx| {
        let layout = DockLayout::tabs().panel_view(panel_handle(center), cx);
        area.set_center(layout, window, cx);
        for (at, ps, s) in docks {
            let layout = ps.into_iter().fold(DockLayout::tabs(), |l, (_, p)| {
                l.panel_view(panel_handle(p), cx)
            });
            area.set_dock(at, layout, window, cx);
            area.set_dock_size(at, s, window, cx);
            if !area.is_dock_open(at) {
                area.toggle_dock(at, window, cx);
            }
        }
    });
    vcx.run_until_parked();
    Drawn {
        vcx,
        area,
        host,
        cover,
        reached,
        panels,
    }
}

impl Drawn<'_> {
    fn select(&mut self, name: &str) {
        let found = self.panels.iter().find(|(n, _)| *n == name);
        let id = found.expect("a fixture panel by that name").1.entity_id();
        self.area
            .update_in(self.vcx, |a, w, cx| a.select_panel(id.into(), w, cx));
        self.vcx.run_until_parked();
    }

    fn wheel(&mut self, at: Point<Pixels>, delta: ScrollDelta) {
        self.vcx.simulate_event(ScrollEvent {
            position: at,
            delta,
            ..Default::default()
        });
        self.vcx.run_until_parked();
    }

    fn set_cover(&mut self, on: bool) {
        self.cover.set(on);
        self.host.update(self.vcx, |_, cx| cx.notify());
        self.vcx.run_until_parked();
    }

    /// Everything that must match: the tab nodes by name, the toolbar buttons and every painted quad.
    fn frame(&mut self) -> Vec<String> {
        self.vcx.run_until_parked();
        let mut out: Vec<String> = self.vcx.update(|window, _| {
            let mut tabs: Vec<String> = snapshots(window)
                .iter()
                .filter(|s| s.role() == Some(Role::Tab))
                .map(|s| {
                    format!(
                        "tab {:?} selected {:?} focused {:?} visible {} at {:?}",
                        s.label(),
                        s.selected(),
                        s.focused(),
                        s.visible(),
                        s.bounds()
                    )
                })
                .collect();
            tabs.sort();
            let quads = window.painted_quads().into_iter().map(|q| {
                format!(
                    "quad {:?} {:?} {:?} {:?} {:?} {:?} {:?}",
                    q.bounds,
                    q.content_mask,
                    q.background,
                    q.border_color,
                    q.border_widths,
                    q.corner_radii,
                    q.border_style
                )
            });
            tabs.into_iter().chain(quads).collect()
        });
        for s in ["dock-tab-bar-menu", "dock-tab-bar-zoom-control"] {
            out.push(format!("{s} {:?}", self.vcx.debug_bounds(s)));
        }
        out.push(format!("wheels let through {}", self.reached.get()));
        out
    }

    fn tab_left(&mut self, name: &str) -> Pixels {
        let snaps = self.vcx.update(|window, _| snapshots(window));
        let tab = snaps
            .iter()
            .find(|s| s.role() == Some(Role::Tab) && s.label() == Some(name));
        tab.unwrap_or_else(|| panic!("a Tab named {name}"))
            .bounds()
            .left()
    }

    fn press(&mut self, key: &str) {
        // A test window has no root to bind Tab: step the window's tab stops as the app's does.
        if key == "tab" {
            self.vcx.update(|window, cx| window.focus_next(cx));
            self.vcx.run_until_parked();
            return;
        }
        let stroke = self.vcx.update(|_, cx| {
            gpui::Keystroke::parse_with_os(key, cx.platform_info().os).expect("a key parses")
        });
        self.vcx.simulate_event(gpui::KeyDownEvent {
            keystroke: stroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        self.vcx
            .simulate_event(gpui::KeyUpEvent { keystroke: stroke });
        self.vcx.run_until_parked();
    }

    /// The focused tab's name and the right group's shown panel.
    fn keys_state(&mut self) -> (Option<String>, usize) {
        let snaps = self.vcx.update(|window, _| snapshots(window));
        let focused = snaps
            .iter()
            .find(|s| s.role() == Some(Role::Tab) && s.focused() == Some(true))
            .and_then(|s| s.label().map(str::to_owned));
        let shown = self.area.read_with(self.vcx, |a, _| {
            a.tabs(DockPlacement::Right)
                .expect("a right group")
                .active_ix
        });
        (focused, shown)
    }
}

const LINES_DOWN: ScrollDelta = ScrollDelta::Lines(point(0., -3.));
const LINES_UP: ScrollDelta = ScrollDelta::Lines(point(0., 3.));

/// Each named state of the scroll walk, in order.
fn scroll_walk(reference: bool, cx: &mut TestAppContext) -> Vec<(&'static str, Vec<String>)> {
    let mut d = draw(reference, ALL, cx);
    let mut out = vec![("a first draw", d.frame())];
    d.wheel(OVER_RIGHT, LINES_DOWN);
    out.push(("c 3 lines down", d.frame()));
    d.wheel(OVER_RIGHT, LINES_UP);
    out.push(("c 3 lines up", d.frame()));
    d.select("R7");
    out.push(("b the off-screen last tab shown", d.frame()));
    d.wheel(OVER_RIGHT, ScrollDelta::Lines(point(0., -200.)));
    out.push(("d a wheel past the end", d.frame()));
    d.wheel(OVER_RIGHT, ScrollDelta::Lines(point(0., 200.)));
    out.push(("d a wheel past the start", d.frame()));
    d.wheel(OVER_RIGHT, ScrollDelta::Pixels(point(px(-60.), px(0.))));
    out.push(("e a trackpad swipe", d.frame()));
    d.wheel(OVER_RIGHT, ScrollDelta::Lines(point(-3., 0.)));
    out.push(("e a horizontal wheel", d.frame()));
    d.wheel(OVER_RIGHT, ScrollDelta::Lines(point(-1., 3.)));
    out.push(("e a diagonal wheel", d.frame()));
    let bottom_at = d.tab_left("B0");
    d.wheel(OVER_RIGHT, LINES_DOWN);
    assert_eq!(d.tab_left("B0"), bottom_at, "f: the bottom bar stays");
    out.push(("f the right bar wheeled", d.frame()));
    d.wheel(OVER_BOTTOM, LINES_DOWN);
    out.push(("f the bottom bar wheeled", d.frame()));
    let at = point(d.tab_left("R1") + px(4.), px(16.));
    d.vcx.simulate_mouse_move(at, None, Modifiers::none());
    out.push(("g hovering R1", d.frame()));
    d.wheel(OVER_LEFT, LINES_DOWN);
    out.push(("h a wheel over a bar that fits", d.frame()));
    d.set_cover(true);
    // One of the two would move the bar wherever it sits.
    d.wheel(OVER_RIGHT, LINES_DOWN);
    d.wheel(OVER_RIGHT, LINES_UP);
    d.set_cover(false);
    out.push(("i a wheel under an occluding overlay", d.frame()));
    out
}

#[gpui::test]
fn our_tab_bar_draws_and_scrolls_like_main_s(cx: &mut TestAppContext) {
    crate::ui::button_test::setup(cx);
    let theirs = scroll_walk(true, cx);
    let ours = scroll_walk(false, cx);
    assert!(
        theirs[0].1.iter().any(|l| l.starts_with("tab ")),
        "main's bar is in the snapshots"
    );
    assert_ne!(
        theirs[0].1, theirs[1].1,
        "main's bar moves on a plain wheel"
    );
    for ((what, t), (_, o)) in theirs.iter().zip(&ours) {
        let diff: Vec<_> = t
            .iter()
            .zip(o)
            .filter(|(a, b)| a != b)
            .map(|(a, b)| format!("  main: {a}\n  ours: {b}"))
            .collect();
        assert!(
            t.len() == o.len() && diff.is_empty(),
            "{what}: {} lines on main, {} on ours\n{}",
            t.len(),
            o.len(),
            diff.join("\n")
        );
    }
}

const KEYS: [&str; 12] = [
    "tab",
    "right",
    "right",
    "left",
    "end",
    "right",
    "right",
    "home",
    "left",
    "cmd-right",
    "left",
    "space",
];

fn key_walk(reference: bool, cx: &mut TestAppContext) -> Vec<(Option<String>, usize)> {
    let mut d = draw(reference, RIGHT_ONLY, cx);
    d.select("R3");
    // The keys start where a user's do: in the center panel, which is not a tab stop.
    let center = d.panels[0].1.clone();
    center.update_in(d.vcx, |p, w, cx| p.focus.focus(w, cx));
    d.vcx.run_until_parked();
    KEYS.iter()
        .map(|k| {
            d.press(k);
            d.keys_state()
        })
        .collect()
}

#[gpui::test]
fn our_tab_bar_takes_keys_like_main_s(cx: &mut TestAppContext) {
    crate::ui::button_test::setup(cx);
    let theirs = key_walk(true, cx);
    let ours = key_walk(false, cx);
    assert_eq!(
        theirs[0].0.as_deref(),
        Some("R3"),
        "on main, Tab enters on the shown tab"
    );
    assert_eq!(
        theirs[11].1, 6,
        "on main, Space showed the focused tab (R6)"
    );
    for (i, key) in KEYS.iter().enumerate() {
        assert_eq!(ours[i], theirs[i], "after {key} (press {})", i + 1);
    }
}

fn render_walk(reference: bool, cx: &mut TestAppContext) -> Vec<(String, Vec<u64>)> {
    let names: Vec<&'static str> = std::iter::once("Center").chain(RIGHT).collect();
    let counts = |names: &[&'static str]| names.iter().map(|n| take_test_count(n)).collect();
    let mut d = draw(reference, RIGHT_ONLY, cx);
    let mut out = vec![("first draw".to_owned(), counts(&names))];
    d.select("R7");
    out.push(("select R7".into(), counts(&names)));
    d.wheel(OVER_RIGHT, LINES_UP);
    out.push(("wheel".into(), counts(&names)));
    d.vcx
        .simulate_mouse_move(point(px(900.), px(16.)), None, Modifiers::none());
    d.vcx.run_until_parked();
    out.push(("hover".into(), counts(&names)));
    for key in ["tab", "left", "left", "space"] {
        d.press(key);
        out.push((key.into(), counts(&names)));
    }
    let at = point(d.tab_left("R5") + px(4.), px(16.));
    d.vcx
        .simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    d.vcx
        .simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    d.vcx.run_until_parked();
    out.push(("click R5".into(), counts(&names)));
    out
}

#[gpui::test]
fn our_tab_bar_renders_no_panel_more_than_main_s(cx: &mut TestAppContext) {
    crate::ui::button_test::setup(cx);
    let theirs = render_walk(true, cx);
    let ours = render_walk(false, cx);
    for ((step, t), (_, o)) in theirs.iter().zip(&ours) {
        for (i, (t, o)) in t.iter().zip(o).enumerate() {
            assert!(
                o <= t,
                "{step}: panel {i} rendered {o} times under ours, {t} under main's"
            );
        }
    }
}
