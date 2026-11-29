//! Own UI kit, stage 6d-2c: a trackpad scroll past either end of the file stretches the text and springs it back, as
//! gpui-component's code editor does on macOS (gpui-base `input/base/state.rs:3035-3090`, bounce on by default there);
//! line deltas (a mouse wheel) only scroll, and a text that fits never bounces. Read as where the first and last
//! lines are drawn, sampled at the same clock times in both editors.

use super::code_editor_harness::{Engine, Spec, bounds_of, box_bounds, code_lines, open};
use super::text_area_harness::to_end;
use gpui::{
    Modifiers, ScrollDelta, ScrollEvent, ScrollSource, TestAppContext, TouchPhase, point, px,
};
use std::time::Duration;

const FRAME: Duration = Duration::from_millis(16);

#[derive(Clone, Copy, Debug)]
enum Delta {
    Pixels(f32),
    Lines(f32),
}

/// The drawn tops of the first and last lines after each packet and through the return.
fn samples(
    cx: &mut TestAppContext,
    engine: Engine,
    text: &str,
    at_end: bool,
    d: Delta,
) -> Vec<[Option<f32>; 2]> {
    let (view, vcx) = open(cx, Spec::new(engine, text));
    if at_end {
        vcx.simulate_keystrokes(to_end());
        vcx.run_until_parked();
    }
    let center = box_bounds(vcx).center();
    let last = text.rfind('\n').map_or(0, |i| i + 1);
    let u16 = |b: usize| text[..b].encode_utf16().count();
    let mut out = Vec::new();
    let mut read = |vcx: &mut gpui::VisualTestContext| {
        let top = |r: std::ops::Range<usize>, vcx: &mut gpui::VisualTestContext| {
            bounds_of(&view, vcx, r).map(|b| (f32::from(b.top()) * 2.).round() / 2.)
        };
        let first = top(0..1, vcx);
        let end = top(u16(last)..u16(last) + 1, vcx);
        out.push([first, end]);
    };
    let phases = [
        TouchPhase::Started,
        TouchPhase::Moved,
        TouchPhase::Moved,
        TouchPhase::Moved,
        TouchPhase::Moved,
        TouchPhase::Ended,
    ];
    for phase in phases {
        let delta = match (d, phase) {
            (_, TouchPhase::Started | TouchPhase::Ended) => {
                ScrollDelta::Pixels(point(px(0.), px(0.)))
            }
            (Delta::Pixels(dy), _) => ScrollDelta::Pixels(point(px(0.), px(dy))),
            (Delta::Lines(dy), _) => ScrollDelta::Lines(point(0., dy)),
        };
        vcx.simulate_event(ScrollEvent {
            position: center,
            delta,
            modifiers: Modifiers::default(),
            touch_phase: phase,
            source: ScrollSource::Pointer,
        });
        vcx.executor().advance_clock(FRAME);
        vcx.run_until_parked();
        read(vcx);
    }
    for _ in 0..40 {
        vcx.executor().advance_clock(FRAME);
        vcx.run_until_parked();
        read(vcx);
    }
    out
}

fn same(cx: &mut TestAppContext, text: &str, at_end: bool, d: Delta) {
    let theirs = samples(cx, Engine::Theirs, text, at_end, d);
    let ours = samples(cx, Engine::Ours, text, at_end, d);
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    record.check("samples", theirs.len().to_string());
    for (i, (o, t)) in ours.iter().zip(&theirs).enumerate() {
        assert_eq!(
            o, t,
            "sample {i} of {d:?}, at the end {at_end}\nours   {ours:?}\ntheirs {theirs:?}"
        );
        record.check(format!("{i}"), format!("{t:?}"));
    }
    record.finish();
}

#[gpui::test]
fn a_trackpad_past_the_end_stretches_and_springs_back_as_theirs(cx: &mut TestAppContext) {
    let text = code_lines(200);
    same(cx, &text, true, Delta::Pixels(-40.));
}

#[gpui::test]
fn a_trackpad_past_the_start_stretches_and_springs_back_as_theirs(cx: &mut TestAppContext) {
    let text = code_lines(200);
    same(cx, &text, false, Delta::Pixels(40.));
}

#[gpui::test]
fn a_wheel_and_a_short_text_never_bounce(cx: &mut TestAppContext) {
    same(cx, &code_lines(200), true, Delta::Lines(-3.));
    same(cx, &code_lines(3), false, Delta::Pixels(40.));
}
