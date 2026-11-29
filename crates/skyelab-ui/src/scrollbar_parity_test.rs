//! Own UI kit, stage 8e, criterion 2: our scrollbar beside gpui-base's, the same list under each, at the app's rem.
//! Each side runs the same walk in its own window (one pointer each); after every step the motion settles and the
//! painted quads and the list offset must be the same. Theirs fades on wall time, so a settle sleeps for real too.

use crate::ScrollbarMode;
use gpui::{
    Context, InteractiveElement as _, IntoElement, ListAlignment, ListState, Modifiers,
    MouseButton, ParentElement as _, Pixels, Point, Render, ScrollDelta, ScrollEvent, Styled as _,
    TestAppContext, VisualTestContext, Window, div, list, point, prelude::FluentBuilder as _, px,
    size,
};
use skyelab_core::{AppearanceSettings, ColorMode};
use std::{cell::Cell, rc::Rc, time::Duration};

/// The pane's place and size in the window; the bar sits on its right edge.
const PANE: Point<Pixels> = point(px(20.), px(20.));
const SIDE: f32 = 300.;
const ROW: f32 = 24.;
const SETTLE: Duration = Duration::from_millis(360);

struct Host {
    reference: bool,
    list: ListState,
    overlay: bool,
    cover: bool,
    covered: Rc<Cell<usize>>,
    /// Presses that reached the pane's parent: a press on the bar stops there.
    reached: Rc<Cell<usize>>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let rows = list(self.list.clone(), |ix, _, _| {
            div()
                .h(px(ROW))
                .child(format!("row {ix}"))
                .into_any_element()
        })
        .size_full();
        let bar = match (self.reference, self.overlay) {
            (true, false) => gpui_base::Scrollbar::vertical(&self.list).into_any_element(),
            (true, true) => gpui_base::Scrollbar::vertical(&self.list)
                .viewport_from_layout()
                .into_any_element(),
            (false, false) => crate::Scrollbar::vertical(&self.list).into_any_element(),
            (false, true) => crate::Scrollbar::vertical(&self.list)
                .viewport_from_layout()
                .into_any_element(),
        };
        let covered = self.covered.clone();
        let reached = self.reached.clone();
        div()
            .id("host")
            .size_full()
            .relative()
            .on_mouse_down(MouseButton::Left, move |_, _, _| {
                reached.set(reached.get() + 1)
            })
            .child(
                div()
                    .absolute()
                    .left(PANE.x)
                    .top(PANE.y)
                    .w(px(SIDE))
                    .h(px(SIDE))
                    .overflow_hidden()
                    .child(rows)
                    .map(|d| match self.overlay {
                        true => d.child(div().absolute().inset_0().child(bar)),
                        false => d.child(bar),
                    }),
            )
            .when(self.cover, |d| {
                d.child(
                    div()
                        .id("cover")
                        .absolute()
                        .inset_0()
                        .occlude()
                        .on_mouse_down(MouseButton::Left, move |_, _, _| {
                            covered.set(covered.get() + 1)
                        }),
                )
            })
    }
}

#[derive(Clone, Copy)]
struct Walk {
    mode: ScrollbarMode,
    dark: bool,
    reduce: bool,
    rows: usize,
    overlay: bool,
}

const fn walk(mode: ScrollbarMode, dark: bool) -> Walk {
    Walk {
        mode,
        dark,
        reduce: false,
        rows: 40,
        overlay: false,
    }
}

struct Rig<'a> {
    vcx: &'a mut VisualTestContext,
    host: gpui::Entity<Host>,
    list: ListState,
    rows: usize,
    out: Vec<(String, String)>,
}

impl Rig<'_> {
    fn settle(&mut self) {
        std::thread::sleep(SETTLE);
        self.vcx.executor().advance_clock(SETTLE);
        for _ in 0..8 {
            let n = self.vcx.update(|window, cx| window.simulate_next_frame(cx));
            self.vcx.run_until_parked();
            if n == 0 {
                break;
            }
        }
    }

    fn record(&mut self, step: &str) {
        self.settle();
        let quads = self.vcx.update(|window, _| {
            window
                .painted_quads()
                .into_iter()
                .map(|q| {
                    format!(
                        "{:?} {:?} {:?} {:?} {:?} {:?}",
                        q.bounds,
                        q.content_mask,
                        q.background,
                        q.border_color,
                        q.border_widths,
                        q.corner_radii
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        });
        let (covered, reached) = self
            .host
            .read_with(self.vcx, |h, _| (h.covered.get(), h.reached.get()));
        let state = format!(
            "offset {:?} covered {covered} reached {reached}\n{quads}",
            self.list.scroll_px_offset_for_scrollbar()
        );
        self.out.push((step.to_string(), state));
    }

    fn wheel(&mut self, delta: ScrollDelta) {
        self.vcx.simulate_event(ScrollEvent {
            position: PANE + point(px(150.), px(150.)),
            delta,
            ..Default::default()
        });
        self.vcx.run_until_parked();
    }

    /// The top of the thumb's track-wide hit area at the list's current offset (gpui-base's geometry, inset 4 px).
    fn thumb_top(&self) -> Pixels {
        let content = ROW * self.rows as f32;
        let length = (SIDE / content * SIDE).clamp(48., SIDE);
        let extent = content - SIDE;
        let off = -f32::from(self.list.scroll_px_offset_for_scrollbar().y);
        PANE.y + px(4. + (off / extent).clamp(0., 1.) * (SIDE - length))
    }

    /// A point on the bar at `y`, inside both the bar's hitbox and the thumb's hit area (which ends 4 px short of the
    /// edge).
    fn at(&self, y: Pixels) -> Point<Pixels> {
        point(PANE.x + px(SIDE - 6.), y)
    }

    fn mv(&mut self, p: Point<Pixels>, pressed: bool) {
        let button = pressed.then_some(MouseButton::Left);
        self.vcx.simulate_mouse_move(p, button, Modifiers::none());
        self.vcx.run_until_parked();
    }

    fn down(&mut self, p: Point<Pixels>) {
        self.vcx
            .simulate_mouse_down(p, MouseButton::Left, Modifiers::none());
        self.vcx.run_until_parked();
    }

    fn up(&mut self, p: Point<Pixels>) {
        self.vcx
            .simulate_mouse_up(p, MouseButton::Left, Modifiers::none());
        self.vcx.run_until_parked();
    }
}

fn open<'a>(reference: bool, w: Walk, cx: &'a mut TestAppContext) -> Rig<'a> {
    cx.update(|cx| {
        cx.set_reduce_motion(w.reduce);
        let mode = if w.dark {
            ColorMode::Dark
        } else {
            ColorMode::Light
        };
        let s = AppearanceSettings {
            mode,
            ..Default::default()
        };
        crate::themes::set(s, cx).detach();
        gpui_component::Theme::set_scrollbar_mode(
            match w.mode {
                ScrollbarMode::Scrolling => gpui_component::scroll::ScrollbarMode::Scrolling,
                ScrollbarMode::Hover => gpui_component::scroll::ScrollbarMode::Hover,
                ScrollbarMode::Always => gpui_component::scroll::ScrollbarMode::Always,
            },
            cx,
        );
        crate::set_scrollbar_mode(w.mode, cx);
    });
    let list = ListState::new(w.rows, ListAlignment::Top, px(1000.));
    let (host, vcx) = cx.add_window_view({
        let list = list.clone();
        move |window, cx| {
            window.set_rem_size(crate::ActiveTheme::theme(&**cx).font_size);
            Host {
                reference,
                list,
                overlay: w.overlay,
                cover: false,
                covered: Rc::default(),
                reached: Rc::default(),
            }
        }
    });
    vcx.simulate_resize(size(px(400.), px(400.)));
    vcx.run_until_parked();
    Rig {
        vcx,
        host,
        list,
        rows: w.rows,
        out: Vec::new(),
    }
}

/// The main walk: wheel, hover, drag, track clicks.
fn main_walk(reference: bool, w: Walk, cx: &mut TestAppContext) -> Vec<(String, String)> {
    let mut r = open(reference, w, cx);
    r.record("a first draw");
    // In Scrolling mode a hidden bar ignores the pointer; in Hover mode this reveals it.
    r.mv(r.at(PANE.y + px(SIDE - 6.)), false);
    r.record("a pointer on the hidden track");
    r.mv(r.at(r.thumb_top() + px(20.)), false);
    r.record("a pointer on the hidden thumb");
    r.mv(PANE + point(px(100.), px(100.)), false);
    r.wheel(ScrollDelta::Lines(point(0., -3.)));
    r.record("b 3 lines down");
    r.wheel(ScrollDelta::Pixels(point(px(0.), px(-120.))));
    r.record("c -120 px");
    let track = r.at(PANE.y + px(SIDE - 6.));
    r.mv(track, false);
    r.record("d on the track");
    let on_thumb = r.at(r.thumb_top() + px(20.));
    r.mv(on_thumb, false);
    r.record("e on the thumb");
    let grab = r.at(r.thumb_top() + px(10.));
    r.down(grab);
    r.record("f grabbed");
    r.mv(grab + point(px(0.), px(50.)), true);
    r.record("f dragged 50");
    r.mv(grab + point(px(0.), px(2000.)), true);
    r.record("f dragged past the end");
    r.up(grab + point(px(0.), px(2000.)));
    r.record("f released");
    // Mid-track points, so the jump lands short of either end and shows the thumb centred on the click.
    let above = r.at(PANE.y + px(120.));
    r.mv(above, false);
    r.down(above);
    r.up(above);
    r.record("g track above the thumb");
    let below = r.at(PANE.y + px(250.));
    r.down(below);
    r.up(below);
    r.record("g track below the thumb");
    r.mv(PANE + point(px(100.), px(100.)), false);
    r.record("pointer off the bar");
    r.out
}

/// The minimum thumb, content that fits, a covered bar, Reduce Motion.
fn edge_walk(reference: bool, w: Walk, cx: &mut TestAppContext) -> Vec<(String, String)> {
    let mut r = open(reference, w, cx);
    r.wheel(ScrollDelta::Lines(point(0., -3.)));
    r.record("3 lines down");
    if r.rows * ROW as usize > SIDE as usize {
        let grab = r.at(r.thumb_top() + px(10.));
        r.mv(grab, false);
        r.record("on the thumb");
        r.down(grab);
        r.mv(grab + point(px(0.), px(400.)), true);
        r.up(grab + point(px(0.), px(400.)));
        r.record("dragged to the end");
        r.host.update(r.vcx, |h, cx| {
            h.cover = true;
            cx.notify();
        });
        r.wheel(ScrollDelta::Lines(point(0., 3.)));
        let grab = r.at(r.thumb_top() + px(10.));
        r.down(grab);
        r.mv(grab + point(px(0.), px(-50.)), true);
        r.up(grab + point(px(0.), px(-50.)));
        r.record("pressed under a cover");
    }
    r.out
}

fn same(
    walk: fn(bool, Walk, &mut TestAppContext) -> Vec<(String, String)>,
    w: Walk,
    cx: &mut TestAppContext,
) {
    crate::button_test::setup(cx);
    let theirs = walk(true, w, cx);
    let ours = walk(false, w, cx);
    assert_eq!(theirs.len(), ours.len());
    let shown = theirs.iter().filter(|(_, s)| s.lines().count() > 1).count();
    if w.rows * ROW as usize > SIDE as usize {
        assert!(
            shown > 0,
            "gpui-base's bar never drew: the walk proves nothing"
        );
    }
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for ((step, t), (_, o)) in theirs.iter().zip(&ours) {
        assert_eq!(o, t, "{step}: ours (left) differs from gpui-base's (right)");
        record.check(step, t);
    }
    record.finish();
}

#[gpui::test]
fn scrolling_mode_light_matches(cx: &mut TestAppContext) {
    same(main_walk, walk(ScrollbarMode::Scrolling, false), cx);
}

#[gpui::test]
fn scrolling_mode_dark_matches(cx: &mut TestAppContext) {
    same(main_walk, walk(ScrollbarMode::Scrolling, true), cx);
}

#[gpui::test]
fn hover_mode_matches(cx: &mut TestAppContext) {
    same(main_walk, walk(ScrollbarMode::Hover, false), cx);
}

#[gpui::test]
fn hover_mode_dark_matches(cx: &mut TestAppContext) {
    same(main_walk, walk(ScrollbarMode::Hover, true), cx);
}

#[gpui::test]
fn always_mode_matches(cx: &mut TestAppContext) {
    same(main_walk, walk(ScrollbarMode::Always, true), cx);
}

#[gpui::test]
fn always_mode_light_matches(cx: &mut TestAppContext) {
    same(main_walk, walk(ScrollbarMode::Always, false), cx);
}

#[gpui::test]
fn the_overlay_viewport_matches(cx: &mut TestAppContext) {
    let w = Walk {
        overlay: true,
        ..walk(ScrollbarMode::Scrolling, false)
    };
    same(main_walk, w, cx);
}

#[gpui::test]
fn reduce_motion_matches(cx: &mut TestAppContext) {
    let w = Walk {
        reduce: true,
        ..walk(ScrollbarMode::Scrolling, false)
    };
    same(edge_walk, w, cx);
}

#[gpui::test]
fn the_minimum_thumb_and_a_covered_bar_match(cx: &mut TestAppContext) {
    let w = Walk {
        rows: 400,
        ..walk(ScrollbarMode::Scrolling, false)
    };
    same(edge_walk, w, cx);
}

#[gpui::test]
fn content_that_fits_draws_no_bar_on_either(cx: &mut TestAppContext) {
    let w = Walk {
        rows: 10,
        ..walk(ScrollbarMode::Hover, false)
    };
    same(edge_walk, w, cx);
}
