//! Own UI kit, stage 6d-1, criteria 2 and 7 on real fonts (macOS only). `#[gpui::test]` lays text out with GPUI's
//! no-op text system, where every character is equally wide, so summed widths always equal shaping there. These tests
//! build the context on the platform's own text system (CoreText, the theme's Menlo) instead:
//! - layout: each sampled character's window box matches gpui-component's code editor to half a pixel, for a
//!   wrapped ASCII line, tab stops, and wrapped lines of accented letters, CJK and emoji (measured, not summed),
//!   and again after the code font size changes in the open window (Settings → Appearance);
//! - speed: opening, scrolling 200 lines and typing at line 5,000 of a 10,000-line and a 1 MB file take no longer
//!   than theirs (the best of five, runs alternating, 25% and 2 ms of slack), and the scroll and the keystroke land where theirs did.

use super::code_editor_harness::{
    Engine, Spec, bounds_of, box_bounds, caret_line, code_lines, go_to_line, open, value,
};
use gpui::{
    Bounds, Modifiers, Pixels, PlatformTextSystem, ScrollDelta, ScrollEvent, ScrollSource,
    TestAppContext, TestDispatcher, TouchPhase, point,
};
use std::ops::Range;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn real_text() -> TestAppContext {
    let text: Arc<dyn PlatformTextSystem> = Arc::new(gpui_apple::AppleTextSystem::new());
    TestAppContext::build_with_text_system(TestDispatcher::new(0), None, text)
}

fn done(cx: TestAppContext) {
    cx.quit();
    cx.run_until_parked();
}

fn boxes(
    engine: Engine,
    text: &str,
    width: f32,
    at: &[Range<usize>],
) -> Vec<Option<Bounds<Pixels>>> {
    let mut cx = real_text();
    let mut spec = Spec::new(engine, text);
    spec.width = width;
    let out = {
        let (view, vcx) = open(&mut cx, spec);
        at.iter()
            .map(|r| bounds_of(&view, vcx, r.clone()))
            .collect()
    };
    done(cx);
    out
}

/// The UTF-16 range of `needle`'s first character in `text`.
fn utf16(text: &str, needle: &str) -> Range<usize> {
    let byte = text.find(needle).expect("in the text");
    let start = text[..byte].encode_utf16().count();
    let first = needle.chars().next().expect("a needle").len_utf16();
    start..start + first
}

#[test]
fn real_fonts_wrap_and_place_text_where_theirs_did() {
    let ascii = (0..30)
        .map(|i| format!("word{i}"))
        .collect::<Vec<_>>()
        .join(" ");
    let wide = (0..12)
        .map(|i| format!("café{i} 你好{i} 🙂{i}"))
        .collect::<Vec<_>>()
        .join(" ");
    let text =
        format!("fn main() {{\n\tlet tab = 1;\n    let a = \"{ascii}\";\n    // {wide}\n}}\n");
    let at = [
        utf16(&text, "let tab"),
        utf16(&text, "tab ="),
        utf16(&text, "word10"),
        utf16(&text, "word29"),
        utf16(&text, "café3"),
        utf16(&text, "你好7"),
        utf16(&text, "🙂11"),
    ];
    let theirs = boxes(Engine::Theirs, &text, 320., &at);
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for (i, t) in theirs.iter().enumerate() {
        record.check(format!("box {i}"), format!("{t:?}"));
    }
    record.finish();
    let ours = boxes(Engine::Ours, &text, 320., &at);
    let near = |a: Pixels, b: Pixels| (f32::from(a) - f32::from(b)).abs() <= 0.5;
    for ((o, t), offset) in ours.iter().zip(&theirs).zip(&at) {
        let (o, t) = (o.expect("ours drawn"), t.expect("theirs drawn"));
        assert!(
            near(o.left(), t.left()) && near(o.top(), t.top()) && near(o.size.width, t.size.width),
            "UTF-16 range {offset:?}: ours {o:?}, theirs {t:?}"
        );
    }
}

/// Each sampled box before and after Settings changes the code font size from the default to 16 px in the open
/// window: summed widths cached for the old size would wrap and place text at the old width.
fn boxes_across_a_size_change(
    engine: Engine,
    text: &str,
    at: &[Range<usize>],
) -> Vec<Option<Bounds<Pixels>>> {
    let mut cx = real_text();
    let mut spec = Spec::new(engine, text);
    spec.width = 320.;
    let out = {
        let (view, vcx) = open(&mut cx, spec);
        let mut out: Vec<_> = at
            .iter()
            .map(|r| bounds_of(&view, vcx, r.clone()))
            .collect();
        vcx.update(|window, cx| {
            let s = skyelab_core::AppearanceSettings {
                code_font_size: 16,
                ..super::themes::get(cx)
            };
            super::themes::set(s, cx).detach();
            window.refresh();
        });
        vcx.run_until_parked();
        out.extend(at.iter().map(|r| bounds_of(&view, vcx, r.clone())));
        out
    };
    done(cx);
    out
}

#[test]
fn a_code_font_size_change_rewraps_as_theirs() {
    let ascii = (0..30)
        .map(|i| format!("word{i}"))
        .collect::<Vec<_>>()
        .join(" ");
    let text = format!("fn main() {{\n    let a = \"{ascii}\";\n}}\n");
    let at = [
        utf16(&text, "word5"),
        utf16(&text, "word17"),
        utf16(&text, "word29"),
    ];
    let theirs = boxes_across_a_size_change(Engine::Theirs, &text, &at);
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for (i, t) in theirs.iter().enumerate() {
        record.check(format!("box {i}"), format!("{t:?}"));
    }
    record.finish();
    let ours = boxes_across_a_size_change(Engine::Ours, &text, &at);
    assert_ne!(theirs[..3], theirs[3..], "the size change moved their text");
    let near = |a: Pixels, b: Pixels| (f32::from(a) - f32::from(b)).abs() <= 0.5;
    for (i, (o, t)) in ours.iter().zip(&theirs).enumerate() {
        let (o, t) = (o.expect("ours drawn"), t.expect("theirs drawn"));
        assert!(
            near(o.left(), t.left()) && near(o.top(), t.top()) && near(o.size.width, t.size.width),
            "sample {i} ({}): ours {o:?}, theirs {t:?}",
            if i < 3 { "before" } else { "after the change" }
        );
    }
}

/// One run's timings (open, scroll, type), where line 200 sits after the scroll, and line 5,000 after typing.
type Run = ([Duration; 3], Option<Bounds<Pixels>>, String);

fn timed(engine: Engine, text: &str) -> Run {
    let mut cx = real_text();
    cx.executor().allow_parking();
    let out = {
        let started = Instant::now();
        let (view, vcx) = open(&mut cx, Spec::new(engine, text));
        let opened = started.elapsed();
        let center = box_bounds(vcx).center();
        let started = Instant::now();
        for _ in 0..5 {
            vcx.simulate_event(ScrollEvent {
                position: center,
                delta: ScrollDelta::Lines(point(0., -40.)),
                modifiers: Modifiers::default(),
                touch_phase: TouchPhase::Moved,
                source: ScrollSource::Pointer,
            });
            vcx.run_until_parked();
        }
        let scrolled = started.elapsed();
        let line_200 = text.match_indices('\n').nth(199).map_or(0, |(i, _)| i + 1);
        // `bounds_of` takes UTF-16 offsets: the same as bytes only for ASCII.
        let line_200 = text[..line_200].encode_utf16().count();
        let place = bounds_of(&view, vcx, line_200..line_200 + 1);
        go_to_line(&view, vcx, 5000);
        let started = Instant::now();
        vcx.simulate_keystrokes("x");
        vcx.run_until_parked();
        let typed = started.elapsed();
        assert_eq!(
            caret_line(&view, vcx),
            5000,
            "{engine:?} typed on line 5,000"
        );
        let line = value(&view, vcx)
            .lines()
            .nth(5000)
            .unwrap_or_default()
            .to_owned();
        ([opened, scrolled, typed], place, line)
    };
    done(cx);
    out
}

pub(super) fn no_slower(text: &str) {
    // The runs alternate, so a burst of load from other tests falls on both editors alike.
    let mut runs: [Vec<Run>; 2] = [Vec::new(), Vec::new()];
    for _ in 0..5 {
        runs[0].push(timed(Engine::Theirs, text));
        runs[1].push(timed(Engine::Ours, text));
    }
    let best = |runs: Vec<Run>| {
        let mut times = [Duration::MAX; 3];
        for (t, _, _) in &runs {
            for (b, t) in times.iter_mut().zip(t) {
                *b = (*b).min(*t);
            }
        }
        let (_, place, line) = runs.into_iter().next().expect("five runs");
        (times, place, line)
    };
    let [theirs, ours] = runs;
    let (theirs, their_place, their_line) = best(theirs);
    let (ours, our_place, our_line) = best(ours);
    // Times can't be frozen (wall clock); the place and the line can.
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    record.check("line 200 after the scroll", format!("{their_place:?}"));
    record.check("line 5000 after typing", &their_line);
    record.finish();
    assert!(
        their_line.starts_with('x'),
        "their keystroke landed: {their_line:?}"
    );
    assert_eq!(our_line, their_line, "the keystroke lands on the same line");
    let (o, t) = (
        our_place.expect("line 200 in view after our scroll"),
        their_place.expect("line 200 in view after their scroll"),
    );
    assert!(
        (f32::from(o.top()) - f32::from(t.top())).abs() <= 0.5,
        "the wheel scrolled ours to {o:?}, theirs to {t:?}"
    );
    for ((what, o), t) in ["open", "scroll", "type"].iter().zip(ours).zip(theirs) {
        assert!(
            o <= t.mul_f32(1.25) + Duration::from_millis(2),
            "{what} took {o:?} against their {t:?} for {} bytes",
            text.len()
        );
    }
}

#[test]
fn ten_thousand_lines_are_no_slower_than_theirs() {
    no_slower(&code_lines(10_000));
}

#[test]
fn a_megabyte_is_no_slower_than_theirs() {
    let mut text = code_lines(45_000);
    text.truncate(text.floor_char_boundary(1 << 20));
    no_slower(&text);
}
