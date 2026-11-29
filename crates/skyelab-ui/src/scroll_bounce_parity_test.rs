//! Own UI kit, stage 8e, criterion 4: our scroll bounce beside gpui-base's `ScrollBounce`, frame by frame. Both read
//! the executor's clock, so each side runs the same wheel script in its own window and every frame must match.

use gpui::{
    AnyElement, Context, IntoElement, ListAlignment, ListState, ParentElement as _, Pixels, Point,
    Render, ScrollDelta, ScrollEvent, Styled as _, TestAppContext, TouchPhase, VisualTestContext,
    Window, canvas, div, list, point, px, size,
};
use std::{cell::Cell, rc::Rc, time::Duration};

const PANE: Point<Pixels> = point(px(20.), px(20.));
const SIDE: f32 = 300.;
const ROW: f32 = 24.;
const FRAME: Duration = Duration::from_millis(16);
/// Over the inner area in the nested case (the pane's lower right quarter), and over the outer one only.
const INNER_AT: Point<Pixels> = point(px(250.), px(250.));
const OUTER_AT: Point<Pixels> = point(px(60.), px(60.));

struct Host {
    reference: bool,
    outer: ListState,
    inner: Option<ListState>,
    tops: [Rc<Cell<f32>>; 2],
}

/// The list inside a box whose top a canvas reports at prepaint, unrounded: the bounce moves the whole box.
fn rows(state: &ListState, top: &Rc<Cell<f32>>) -> AnyElement {
    let top = top.clone();
    div()
        .size_full()
        .relative()
        .child(
            canvas(
                move |b, _, _| top.set(f32::from(b.origin.y)),
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size(px(1.)),
        )
        .child(
            list(state.clone(), |ix, _, _| {
                div()
                    .h(px(ROW))
                    .child(format!("row {ix}"))
                    .into_any_element()
            })
            .size_full(),
        )
        .into_any_element()
}

impl Host {
    fn bounce(&self, id: &'static str, state: &ListState, child: AnyElement) -> AnyElement {
        if self.reference {
            gpui_base::ScrollBounce::new(id, state, child).into_any_element()
        } else {
            crate::ScrollBounce::new(id, state, child).into_any_element()
        }
    }
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut content = div()
            .size_full()
            .relative()
            .child(rows(&self.outer, &self.tops[0]));
        if let Some(inner) = &self.inner {
            content = content.child(
                div()
                    .absolute()
                    .left(px(SIDE / 2.))
                    .top(px(SIDE / 2.))
                    .w(px(SIDE / 2.))
                    .h(px(SIDE / 2.))
                    .child(self.bounce("inner-bounce", inner, rows(inner, &self.tops[1]))),
            );
        }
        div().size_full().relative().child(
            div()
                .absolute()
                .left(PANE.x)
                .top(PANE.y)
                .w(px(SIDE))
                .h(px(SIDE))
                .child(self.bounce("outer-bounce", &self.outer, content.into_any_element())),
        )
    }
}

struct Rig<'a> {
    vcx: &'a mut VisualTestContext,
    outer: ListState,
    inner: Option<ListState>,
    tops: [Rc<Cell<f32>>; 2],
    out: Vec<String>,
}

impl Rig<'_> {
    fn frame(&mut self) {
        self.vcx.executor().advance_clock(FRAME);
        self.vcx.update(|window, cx| window.simulate_next_frame(cx));
        self.vcx.run_until_parked();
        let mut line = format!(
            "outer {:.3} shift {:.4}",
            f32::from(self.outer.scroll_px_offset_for_scrollbar().y),
            shift(&self.tops[0], PANE.y)
        );
        if let Some(inner) = &self.inner {
            line += &format!(
                " inner {:.3} shift {:.4}",
                f32::from(inner.scroll_px_offset_for_scrollbar().y),
                shift(&self.tops[1], PANE.y + px(SIDE / 2.))
            );
        }
        self.out.push(line);
    }

    fn send(&mut self, at: Point<Pixels>, delta: ScrollDelta, phase: TouchPhase) {
        self.vcx.simulate_event(ScrollEvent {
            position: PANE + at,
            delta,
            touch_phase: phase,
            ..Default::default()
        });
        self.vcx.run_until_parked();
        self.frame();
    }

    fn px(&mut self, dy: f32, phase: TouchPhase) {
        self.send(OUTER_AT, ScrollDelta::Pixels(point(px(0.), px(dy))), phase);
    }

    fn settle(&mut self) {
        for _ in 0..60 {
            self.frame();
        }
    }

    fn hold(&mut self, ms: u64) {
        for _ in 0..ms / 16 {
            self.frame();
        }
    }

    fn scroll_to_end(&mut self) {
        self.outer.scroll_to_end();
        self.vcx.run_until_parked();
        self.frame();
    }
}

/// How far the content is drawn from where its list put it (the bounce's stretch), 0 when within rounding.
fn shift(drawn: &Cell<f32>, top: Pixels) -> f32 {
    let d = drawn.get() - f32::from(top);
    if d.abs() < 5e-4 { 0. } else { d }
}

type Script = fn(&mut Rig);

fn run(
    reference: bool,
    rows: usize,
    nested: bool,
    reduce: bool,
    script: Script,
    cx: &mut TestAppContext,
) -> Vec<String> {
    cx.update(|cx| cx.set_reduce_motion(reduce));
    let outer = ListState::new(rows, ListAlignment::Top, px(1000.));
    let inner = nested.then(|| ListState::new(40, ListAlignment::Top, px(1000.)));
    let tops: [Rc<Cell<f32>>; 2] = Default::default();
    let (_, vcx) = cx.add_window_view({
        let (outer, inner, tops) = (outer.clone(), inner.clone(), tops.clone());
        move |window, cx| {
            window.set_rem_size(crate::ActiveTheme::theme(&**cx).font_size);
            Host {
                reference,
                outer,
                inner,
                tops,
            }
        }
    });
    vcx.simulate_resize(size(px(400.), px(400.)));
    vcx.run_until_parked();
    let mut r = Rig {
        vcx,
        outer,
        inner,
        tops,
        out: Vec::new(),
    };
    r.frame();
    script(&mut r);
    r.settle();
    r.out
}

fn same(rows: usize, nested: bool, reduce: bool, script: Script, cx: &mut TestAppContext) {
    crate::button_test::setup(cx);
    let theirs = run(true, rows, nested, reduce, script, cx);
    let ours = run(false, rows, nested, reduce, script, cx);
    assert_eq!(theirs.len(), ours.len());
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for (n, (t, o)) in theirs.iter().zip(&ours).enumerate() {
        assert_eq!(
            o, t,
            "frame {n}: ours (left) differs from gpui-base's (right)"
        );
        record.check(n, t);
    }
    record.finish();
}

fn pull_top(r: &mut Rig) {
    r.px(0., TouchPhase::Started);
    for _ in 0..10 {
        r.px(30., TouchPhase::Moved);
    }
    r.px(0., TouchPhase::Ended);
}

fn hold_bottom(r: &mut Rig) {
    r.scroll_to_end();
    r.px(0., TouchPhase::Started);
    for _ in 0..8 {
        r.px(-40., TouchPhase::Moved);
    }
    r.hold(300);
    r.px(0., TouchPhase::Ended);
}

fn fling_bottom(r: &mut Rig) {
    r.px(0., TouchPhase::Started);
    for _ in 0..4 {
        r.px(-80., TouchPhase::Moved);
    }
    r.px(-80., TouchPhase::Ended);
    for _ in 0..20 {
        r.px(-60., TouchPhase::Moved);
    }
}

/// A finger lets go mid-list, and its momentum runs into the end 224 ms later: still the same gesture (a 250 ms gap
/// ends one), so the edge is thrown; as a new gesture on macOS it would only stop.
fn momentum_after_a_pause(r: &mut Rig) {
    r.outer.scroll_to(gpui::ListOffset {
        item_ix: 12,
        offset_in_item: px(0.),
    });
    r.frame();
    r.px(0., TouchPhase::Started);
    for _ in 0..3 {
        r.px(-40., TouchPhase::Moved);
    }
    r.px(0., TouchPhase::Ended);
    r.hold(224);
    for _ in 0..10 {
        r.px(-80., TouchPhase::Moved);
    }
}

fn smooth_mouse_at_top(r: &mut Rig) {
    for _ in 0..6 {
        r.px(25., TouchPhase::Moved);
    }
}

fn lines_drop_a_stretch(r: &mut Rig) {
    pull_top(r);
    r.hold(48);
    for _ in 0..3 {
        r.send(
            OUTER_AT,
            ScrollDelta::Lines(point(0., 1.)),
            TouchPhase::Moved,
        );
    }
}

fn touch_and_lift(r: &mut Rig) {
    r.px(0., TouchPhase::Started);
    for _ in 0..5 {
        r.px(30., TouchPhase::Moved);
    }
    r.px(0., TouchPhase::Ended);
    r.hold(32);
    r.px(0., TouchPhase::Started);
    r.px(0., TouchPhase::Moved);
}

fn nested_inner(r: &mut Rig) {
    for _ in 0..4 {
        r.send(
            INNER_AT,
            ScrollDelta::Pixels(point(px(0.), px(-50.))),
            TouchPhase::Moved,
        );
    }
    r.send(
        INNER_AT,
        ScrollDelta::Pixels(point(px(0.), px(0.))),
        TouchPhase::Started,
    );
    for _ in 0..5 {
        r.send(
            INNER_AT,
            ScrollDelta::Pixels(point(px(0.), px(40.))),
            TouchPhase::Moved,
        );
    }
    r.send(
        INNER_AT,
        ScrollDelta::Pixels(point(px(0.), px(0.))),
        TouchPhase::Ended,
    );
}

#[gpui::test]
fn a_finger_pulling_past_the_top_matches(cx: &mut TestAppContext) {
    same(40, false, false, pull_top, cx);
}

#[gpui::test]
fn a_held_pull_past_the_bottom_matches(cx: &mut TestAppContext) {
    same(40, false, false, hold_bottom, cx);
}

#[gpui::test]
fn a_fling_into_the_bottom_matches(cx: &mut TestAppContext) {
    same(40, false, false, fling_bottom, cx);
}

#[gpui::test]
fn momentum_after_a_pause_matches(cx: &mut TestAppContext) {
    same(40, false, false, momentum_after_a_pause, cx);
}

#[gpui::test]
fn a_smooth_mouse_at_the_top_matches(cx: &mut TestAppContext) {
    same(40, false, false, smooth_mouse_at_top, cx);
}

#[gpui::test]
fn line_deltas_match(cx: &mut TestAppContext) {
    same(40, false, false, lines_drop_a_stretch, cx);
}

#[gpui::test]
fn a_touch_and_lift_while_stretched_matches(cx: &mut TestAppContext) {
    same(40, false, false, touch_and_lift, cx);
}

#[gpui::test]
fn reduce_motion_matches(cx: &mut TestAppContext) {
    same(40, false, true, pull_top, cx);
}

#[gpui::test]
fn a_list_that_fits_matches(cx: &mut TestAppContext) {
    same(5, false, false, pull_top, cx);
}

#[gpui::test]
fn a_nested_area_takes_its_own_wheel_on_both(cx: &mut TestAppContext) {
    same(40, true, false, nested_inner, cx);
}

/// The walk must reach a stretch on macOS (bounce on by default there), or every case above compares two still lists.
#[gpui::test]
fn gpui_base_s_bounce_stretches_in_the_harness(cx: &mut TestAppContext) {
    crate::button_test::setup(cx);
    let theirs = run(true, 40, false, false, pull_top, cx);
    let moved = theirs.iter().any(|l| !l.contains("shift 0.0000"));
    assert_eq!(moved, cfg!(target_os = "macos"), "stretched: {theirs:#?}");
}
