//! Own UI kit, stage 8e, criterion 5: the same input walk under gpui-base's scrollbar and bounce and under ours; the
//! host view never renders more often under ours.

use crate::debug_renders::take_test_count;
use gpui::{
    AnyElement, Context, IntoElement, ListAlignment, ListState, Modifiers, MouseButton,
    ParentElement as _, Pixels, Point, Render, ScrollDelta, ScrollEvent, Styled as _,
    TestAppContext, TouchPhase, VisualTestContext, Window, div, list, point, px, size,
};
use std::time::Duration;

const PANE: Point<Pixels> = point(px(20.), px(20.));
const SIDE: f32 = 300.;

struct Host {
    reference: bool,
    list: ListState,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let name = if self.reference {
            "bar-theirs"
        } else {
            "bar-ours"
        };
        let _render = crate::debug_renders::count(name);
        let rows = list(self.list.clone(), |ix, _, _| {
            div()
                .h(px(24.))
                .child(format!("row {ix}"))
                .into_any_element()
        })
        .size_full();
        let (bounce, bar): (AnyElement, AnyElement) = if self.reference {
            (
                gpui_base::ScrollBounce::new("b", &self.list, rows).into_any_element(),
                gpui_base::Scrollbar::vertical(&self.list).into_any_element(),
            )
        } else {
            (
                crate::ScrollBounce::new("b", &self.list, rows).into_any_element(),
                crate::Scrollbar::vertical(&self.list).into_any_element(),
            )
        };
        div().size_full().relative().child(
            div()
                .absolute()
                .left(PANE.x)
                .top(PANE.y)
                .w(px(SIDE))
                .h(px(SIDE))
                .child(bounce)
                .child(bar),
        )
    }
}

fn frames(vcx: &mut VisualTestContext, n: usize) {
    for _ in 0..n {
        vcx.executor().advance_clock(Duration::from_millis(16));
        vcx.update(|window, cx| window.simulate_next_frame(cx));
        vcx.run_until_parked();
    }
}

fn walk(reference: bool, cx: &mut TestAppContext) -> Vec<(&'static str, u64)> {
    let name = if reference { "bar-theirs" } else { "bar-ours" };
    let list = ListState::new(40, ListAlignment::Top, px(1000.));
    let (_, vcx) = cx.add_window_view({
        let list = list.clone();
        move |window, cx| {
            window.set_rem_size(crate::ActiveTheme::theme(&**cx).font_size);
            Host { reference, list }
        }
    });
    vcx.simulate_resize(size(px(400.), px(400.)));
    vcx.run_until_parked();
    let mut out = vec![("first draw", take_test_count(name))];
    let thumb = PANE + point(px(SIDE - 6.), px(30.));
    let mut step =
        |what: &'static str, vcx: &mut VisualTestContext, f: &dyn Fn(&mut VisualTestContext)| {
            f(vcx);
            vcx.run_until_parked();
            frames(vcx, 30);
            out.push((what, take_test_count(name)));
        };
    step("wheel", vcx, &|v| {
        v.simulate_event(ScrollEvent {
            position: PANE + point(px(150.), px(150.)),
            delta: ScrollDelta::Lines(point(0., -3.)),
            ..Default::default()
        })
    });
    step("hover the track", vcx, &|v| {
        v.simulate_mouse_move(
            PANE + point(px(SIDE - 6.), px(SIDE - 4.)),
            None,
            Modifiers::none(),
        )
    });
    step("hover the thumb", vcx, &|v| {
        v.simulate_mouse_move(thumb, None, Modifiers::none())
    });
    step("drag", vcx, &|v| {
        v.simulate_mouse_down(thumb, MouseButton::Left, Modifiers::none());
        for dy in 1..=20 {
            let p = thumb + point(px(0.), px(dy as f32 * 3.));
            v.simulate_mouse_move(p, MouseButton::Left, Modifiers::none());
            v.run_until_parked();
        }
        v.simulate_mouse_up(
            thumb + point(px(0.), px(60.)),
            MouseButton::Left,
            Modifiers::none(),
        );
    });
    step("click the track", vcx, &|v| {
        let p = PANE + point(px(SIDE - 6.), px(10.));
        v.simulate_mouse_down(p, MouseButton::Left, Modifiers::none());
        v.simulate_mouse_up(p, MouseButton::Left, Modifiers::none());
    });
    step("leave", vcx, &|v| {
        v.simulate_mouse_move(PANE + point(px(100.), px(100.)), None, Modifiers::none())
    });
    step("idle 3 s", vcx, &|v| frames(v, 190));
    step("bounce pull and release", vcx, &|v| {
        list.scroll_to(gpui::ListOffset::default());
        for (dy, phase) in [
            (0., TouchPhase::Started),
            (40., TouchPhase::Moved),
            (40., TouchPhase::Moved),
            (0., TouchPhase::Ended),
        ] {
            v.simulate_event(ScrollEvent {
                position: PANE + point(px(150.), px(150.)),
                delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
                touch_phase: phase,
                ..Default::default()
            });
            v.run_until_parked();
        }
    });
    out
}

#[gpui::test]
fn ours_renders_the_host_no_more_than_gpui_base_s(cx: &mut TestAppContext) {
    crate::button_test::setup(cx);
    let theirs = walk(true, cx);
    let ours = walk(false, cx);
    assert!(
        theirs.iter().map(|(_, n)| n).sum::<u64>() > 0,
        "nothing counted: the walk proves nothing"
    );
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for ((step, t), (_, o)) in theirs.iter().zip(&ours) {
        assert!(
            o <= t,
            "{step}: the host rendered {o} times under ours, {t} under gpui-base's"
        );
        record.check(step, t.to_string());
    }
    record.finish();
}

/// gpui-base caps a thumb drag at 120 redraws a second on wall time, which a slow test draw always exceeds, so the
/// walk above can't see the cap: on the test clock, 20 moves inside one 8.3 ms window redraw the host at most twice
/// (the first move, then one trailing redraw).
#[gpui::test]
fn a_thumb_drag_redraws_at_most_120_times_a_second(cx: &mut TestAppContext) {
    crate::button_test::setup(cx);
    let list = ListState::new(40, ListAlignment::Top, px(1000.));
    let (_, vcx) = cx.add_window_view({
        let list = list.clone();
        move |window, cx| {
            window.set_rem_size(crate::ActiveTheme::theme(&**cx).font_size);
            Host {
                reference: false,
                list,
            }
        }
    });
    vcx.simulate_resize(size(px(400.), px(400.)));
    vcx.simulate_event(ScrollEvent {
        position: PANE + point(px(150.), px(150.)),
        delta: ScrollDelta::Lines(point(0., -1.)),
        ..Default::default()
    });
    vcx.run_until_parked();
    frames(vcx, 30);
    let thumb = PANE + point(px(SIDE - 6.), px(30.));
    vcx.simulate_mouse_down(thumb, MouseButton::Left, Modifiers::none());
    vcx.run_until_parked();
    take_test_count("bar-ours");
    for dy in 1..=20 {
        let p = thumb + point(px(0.), px(dy as f32 * 3.));
        vcx.simulate_mouse_move(p, MouseButton::Left, Modifiers::none());
        vcx.run_until_parked();
    }
    let during = take_test_count("bar-ours");
    vcx.executor().advance_clock(Duration::from_millis(10));
    vcx.run_until_parked();
    let trailing = take_test_count("bar-ours");
    assert!(during <= 1, "20 moves in one window redrew {during} times");
    assert_eq!(trailing, 1, "the last move's trailing redraw");
    assert!(
        list.scroll_px_offset_for_scrollbar().y < px(-20.),
        "the drag moved the list"
    );
}

/// Pointer moves along a shown bar that don't change what is hovered redraw nothing (gpui-base redraws only when the
/// hover changes), so a pointer drifting over a list's bar doesn't redraw the whole list per move.
#[gpui::test]
fn moves_along_a_shown_bar_redraw_nothing(cx: &mut TestAppContext) {
    crate::button_test::setup(cx);
    let list = ListState::new(40, ListAlignment::Top, px(1000.));
    let (_, vcx) = cx.add_window_view({
        let list = list.clone();
        move |window, cx| {
            window.set_rem_size(crate::ActiveTheme::theme(&**cx).font_size);
            Host {
                reference: false,
                list,
            }
        }
    });
    vcx.simulate_resize(size(px(400.), px(400.)));
    vcx.simulate_event(ScrollEvent {
        position: PANE + point(px(150.), px(150.)),
        delta: ScrollDelta::Lines(point(0., -1.)),
        ..Default::default()
    });
    vcx.run_until_parked();
    frames(vcx, 30);
    let track = PANE + point(px(SIDE - 6.), px(SIDE - 60.));
    vcx.simulate_mouse_move(track, None, Modifiers::none());
    vcx.run_until_parked();
    frames(vcx, 30);
    take_test_count("bar-ours");
    for dy in 1..=5 {
        let p = track + point(px(0.), px(dy as f32 * 4.));
        vcx.simulate_mouse_move(p, None, Modifiers::none());
        vcx.run_until_parked();
    }
    assert_eq!(
        take_test_count("bar-ours"),
        0,
        "moves that hovered nothing new redrew the host"
    );
}
