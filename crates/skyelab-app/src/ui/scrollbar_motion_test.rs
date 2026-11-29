//! Own UI kit, stage 8e, criterion 3: our scrollbar's fade, slide and width, frame by frame on the test clock, against
//! gpui-base's own motion (`scrollbar_reference.rs`, frozen) fed the same events at the same times. gpui-base's element
//! can't be stepped (it reads wall time), so its math is the reference.

use super::scrollbar_reference::{Painted, RefBar, RefMode};
use crate::ui::ScrollbarMode;
use gpui::{
    Context, Hsla, IntoElement, ListAlignment, ListState, Modifiers, MouseButton,
    ParentElement as _, Pixels, Point, Render, ScrollDelta, ScrollEvent, Styled as _,
    TestAppContext, VisualTestContext, Window, div, list, point, px, size,
};
use std::{cell::RefCell, rc::Rc, time::Duration, time::Instant};

const PANE: Point<Pixels> = point(px(20.), px(20.));
const SIDE: f32 = 300.;
const ROW: f32 = 24.;
const ROWS: usize = 40;
const GAPS: [u64; 3] = [7, 16, 33];

struct Host {
    list: ListState,
    drawn: Rc<RefCell<Vec<Instant>>>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.drawn.borrow_mut().push(cx.background_executor().now());
        div().size_full().relative().child(
            div()
                .absolute()
                .left(PANE.x)
                .top(PANE.y)
                .w(px(SIDE))
                .h(px(SIDE))
                .overflow_hidden()
                .child(
                    list(self.list.clone(), |ix, _, _| {
                        div().h(px(ROW)).child(format!("row {ix}")).into_any_element()
                    })
                    .size_full(),
                )
                .child(crate::ui::Scrollbar::vertical(&self.list)),
        )
    }
}

struct Rig<'a> {
    vcx: &'a mut VisualTestContext,
    list: ListState,
    drawn: Rc<RefCell<Vec<Instant>>>,
    bar: RefBar,
    colors: (Hsla, Hsla),
    frames: usize,
}

fn open(mode: ScrollbarMode, reduce: bool, cx: &mut TestAppContext) -> Rig<'_> {
    crate::ui::button_test::setup(cx);
    cx.update(|cx| {
        cx.set_reduce_motion(reduce);
        crate::ui::set_scrollbar_mode(mode, cx);
    });
    let list = ListState::new(ROWS, ListAlignment::Top, px(1000.));
    let drawn = Rc::new(RefCell::new(Vec::new()));
    let (_, vcx) = cx.add_window_view({
        let (list, drawn) = (list.clone(), drawn.clone());
        move |window, cx| {
            window.set_rem_size(crate::ui::ActiveTheme::theme(&**cx).font_size);
            Host { list, drawn }
        }
    });
    vcx.simulate_resize(size(px(400.), px(400.)));
    let colors = vcx.update(|_, cx| {
        let t = crate::ui::ActiveTheme::theme(cx);
        (t.scrollbar_thumb, t.scrollbar_thumb_hover)
    });
    let now = vcx.executor().now();
    let rm = match mode {
        ScrollbarMode::Scrolling => RefMode::Scrolling,
        ScrollbarMode::Hover => RefMode::Hover,
        ScrollbarMode::Always => RefMode::Always,
    };
    let mut r = Rig {
        vcx,
        list,
        drawn,
        bar: RefBar::new(rm, reduce, now),
        colors,
        frames: 0,
    };
    r.vcx.run_until_parked();
    r.check("first draw");
    r
}

impl Rig<'_> {
    fn now(&self) -> Instant {
        self.vcx.executor().now()
    }

    fn offset(&self) -> Pixels {
        self.list.scroll_px_offset_for_scrollbar().y
    }

    /// Feeds every draw since the last check to the reference, then compares the last one with our painted thumb.
    fn check(&mut self, what: &str) {
        let drawn: Vec<_> = self.drawn.borrow_mut().drain(..).collect();
        let mut last: Option<Painted> = None;
        for at in drawn {
            last = Some(self.bar.prepaint(self.offset(), at));
        }
        let Some(want) = last else { return };
        // Quads are in device pixels; turn them back into window points.
        let (thumb, scale) = self.vcx.update(|window, _| {
            let scale = window.scale_factor();
            let thumb = window.painted_quads().into_iter().find(|q| {
                q.bounds.size.width.0 < 9. * scale && q.bounds.size.height.0 > 20. * scale
            });
            (thumb, scale)
        });
        let base = if want.hot { self.colors.1 } else { self.colors.0 };
        // GPUI snaps each quad edge to device pixels, halves toward zero (gpui-pre util.rs round_to_device_pixel).
        let snap = |v: f32| {
            let d = v * scale;
            let r = if (d - d.trunc()).abs() == 0.5 { d.trunc() } else { d.round() };
            r / scale
        };
        let want_w = f32::from(want.width);
        let left = f32::from(PANE.x + px(SIDE - 4.) + want.slide) - want_w;
        let clipped = left >= f32::from(PANE.x) + SIDE;
        match thumb {
            None => assert!(
                base.a * want.opacity == 0. || clipped,
                "{what}: no thumb drawn, the reference shows it at {want:?}"
            ),
            Some(q) => {
                let got = q.background.as_solid().expect("a solid thumb");
                let a = base.a * want.opacity;
                assert!((got.a - a).abs() <= 1e-4, "{what}: alpha {} want {a} ({want:?})", got.a);
                let w = q.bounds.size.width.0 / scale;
                let want_w = snap(left + want_w) - snap(left);
                assert!((w - want_w).abs() <= 0.01, "{what}: width {w} want {want:?}");
                let x = q.bounds.origin.x.0 / scale;
                assert!((x - snap(left)).abs() <= 0.01, "{what}: left edge {x} want {left} ({want:?})");
            }
        }
    }

    /// Frames for `total` ms of test clock at the 7/16/33 ms gaps, each checked.
    fn run(&mut self, total: u64, what: &str) -> usize {
        let (mut t, mut asked) = (0, 0);
        while t < total {
            let gap = GAPS[self.frames % GAPS.len()];
            self.frames += 1;
            t += gap;
            self.vcx.executor().advance_clock(Duration::from_millis(gap));
            asked += self.vcx.update(|window, cx| window.simulate_next_frame(cx));
            self.vcx.run_until_parked();
            let now = self.now();
            let drew = !self.drawn.borrow().is_empty();
            if self.bar.timer_fires(now) {
                assert!(drew, "{what} at {t} ms: the hold ended and nothing redrew");
            }
            self.check(&format!("{what} at {t} ms"));
        }
        asked
    }

    /// The bar settles (a fresh 2 s hold and the 500 ms fade fit in 3 s), then 3 s more ask for no frame.
    fn rests(&mut self, what: &str) {
        self.run(3000, what);
        let asked = self.run(3000, what);
        assert_eq!(asked, 0, "{what}: frames still asked for once settled");
    }

    fn wheel(&mut self, lines: f32) {
        self.vcx.simulate_event(ScrollEvent {
            position: PANE + point(px(150.), px(150.)),
            delta: ScrollDelta::Lines(point(0., lines)),
            ..Default::default()
        });
        self.vcx.run_until_parked();
        self.check("after a wheel");
    }

    fn thumb(&self) -> (Pixels, Pixels) {
        let content = ROW * ROWS as f32;
        let length = (SIDE / content * SIDE).clamp(48., SIDE);
        let off = -f32::from(self.offset());
        let top = PANE.y + px(4. + (off / (content - SIDE)).clamp(0., 1.) * (SIDE - length));
        (top, top + px(length - 8.))
    }

    /// Moves the pointer: `Some(true)` onto the thumb, `Some(false)` onto the track below it, `None` off the bar.
    fn point_at(&mut self, at: Option<bool>, pressed: bool) {
        let (top, bottom) = self.thumb();
        let x = PANE.x + px(SIDE - 6.);
        let p = match at {
            Some(true) => point(x, top + px(10.)),
            Some(false) => point(x, PANE.y + px(SIDE - 2.)),
            None => PANE + point(px(100.), px(100.)),
        };
        let on_thumb = at == Some(true) || (at == Some(false) && p.y <= bottom);
        let now = self.now();
        self.bar.mouse_move(at.is_some(), on_thumb, now);
        let button = pressed.then_some(MouseButton::Left);
        self.vcx.simulate_mouse_move(p, button, Modifiers::none());
        self.vcx.run_until_parked();
        self.check("after a move");
    }

    fn press(&mut self) {
        let (top, _) = self.thumb();
        self.bar.press_thumb();
        let p = point(PANE.x + px(SIDE - 6.), top + px(10.));
        self.vcx.simulate_mouse_down(p, MouseButton::Left, Modifiers::none());
        self.vcx.run_until_parked();
        self.check("after a press");
    }

    fn release(&mut self) {
        let (top, _) = self.thumb();
        let now = self.now();
        self.bar.release(now);
        let p = point(PANE.x + px(SIDE - 6.), top + px(10.));
        self.vcx.simulate_mouse_up(p, MouseButton::Left, Modifiers::none());
        self.vcx.run_until_parked();
        self.check("after a release");
    }
}

#[gpui::test]
fn a_wheel_fades_in_holds_and_fades_out_with_no_input(cx: &mut TestAppContext) {
    let mut r = open(ScrollbarMode::Scrolling, false, cx);
    r.wheel(-3.);
    r.run(2700, "fade in, hold, fade out");
    r.rests("after the fade out");
}

#[gpui::test]
fn a_wheel_during_the_fade_out_reverses_it(cx: &mut TestAppContext) {
    let mut r = open(ScrollbarMode::Scrolling, false, cx);
    r.wheel(-3.);
    r.run(2250, "into the fade out");
    r.wheel(-1.);
    r.run(600, "reversed");
    r.rests("after the second hold");
}

#[gpui::test]
fn hovering_the_thumb_widens_it_and_leaving_narrows_it(cx: &mut TestAppContext) {
    let mut r = open(ScrollbarMode::Scrolling, false, cx);
    r.wheel(-3.);
    r.run(400, "shown");
    r.point_at(Some(true), false);
    r.run(400, "widening");
    r.point_at(None, false);
    r.run(400, "narrowing");
    r.rests("after the leave");
}

#[gpui::test]
fn hover_mode_slides_the_thumb_in_and_out(cx: &mut TestAppContext) {
    let mut r = open(ScrollbarMode::Hover, false, cx);
    r.point_at(Some(true), false);
    r.run(400, "sliding in");
    r.point_at(None, false);
    r.run(2700, "held, then sliding out");
    r.rests("hidden again");
}

#[gpui::test]
fn a_hidden_bar_ignores_the_pointer_in_scrolling_mode(cx: &mut TestAppContext) {
    let mut r = open(ScrollbarMode::Scrolling, false, cx);
    r.point_at(Some(false), false);
    r.point_at(Some(true), false);
    let asked = r.run(600, "pointer on the hidden bar");
    assert_eq!(asked, 0, "a hidden bar asked for frames");
    r.rests("still hidden");
}

#[gpui::test]
fn the_hold_restarts_when_the_pointer_leaves(cx: &mut TestAppContext) {
    let mut r = open(ScrollbarMode::Scrolling, false, cx);
    r.wheel(-3.);
    r.run(400, "shown");
    r.point_at(Some(false), false);
    r.run(3000, "held while on the bar");
    r.point_at(None, false);
    r.run(2700, "held 2 s after the leave, then fading");
    r.rests("hidden");
}

#[gpui::test]
fn the_hold_restarts_when_a_drag_ends(cx: &mut TestAppContext) {
    let mut r = open(ScrollbarMode::Scrolling, false, cx);
    r.wheel(-3.);
    r.run(400, "shown");
    r.point_at(Some(true), false);
    r.press();
    // Off the bar while still dragging: the leave stamps the hold, and only the release can restart it.
    r.point_at(None, true);
    r.run(3000, "held while dragging off the bar");
    r.release();
    r.run(2700, "held after the release, then fading");
    r.rests("hidden");
}

#[gpui::test]
fn always_mode_shows_at_once_and_only_the_width_moves(cx: &mut TestAppContext) {
    let mut r = open(ScrollbarMode::Always, false, cx);
    r.run(50, "shown at once");
    r.point_at(Some(true), false);
    r.run(400, "widening");
    r.point_at(None, false);
    r.rests("resting");
}

#[gpui::test]
fn reduce_motion_snaps_every_change(cx: &mut TestAppContext) {
    let mut r = open(ScrollbarMode::Scrolling, true, cx);
    r.wheel(-3.);
    r.point_at(Some(true), false);
    r.run(100, "snapped");
    r.point_at(None, false);
    r.run(2200, "held, then gone at once");
    r.rests("hidden");
}
