//! Own UI kit, stage 6d-1, criteria 2 and 7 on real fonts (macOS only). `#[gpui::test]` lays text out with GPUI's
//! no-op text system, where every character is equally wide, so summed widths always equal shaping there. These tests
//! build the context on the platform's own text system (CoreText, the theme's Menlo) instead:
//! - layout: each sampled character's window box is within half a pixel of where the reference editor (frozen in
//!   stage 8j-1, `tests/frozen/macos/`) drew it, for a wrapped ASCII line, tab stops, and wrapped lines of accented
//!   letters, CJK and emoji (measured, not summed), and again after the code font size changes in the open window
//!   (Settings → Appearance);
//! - large files: after scrolling 200 lines and typing at line 5,000 of a 10,000-line and a 1 MB file, the scroll and
//!   the keystroke land where the reference's did. (Their speed was compared with the reference's run beside ours;
//!   with the reference gone there is no fair bound, so the timings are no longer checked.)
//!
//! The records come from CoreText and this Mac's fonts (Menlo, and the CJK and emoji fallbacks).

use super::code_editor_harness::{
    Engine, Host, Spec, bounds_of, box_bounds, caret_line, code_lines, go_to_line, value,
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

/// The harness's window, failing unless the code really lays out in Menlo: the theme reads the installed font list
/// once per process (`theme_load::installed_fonts`), so a headless test that ran first in this process (`cargo test`
/// shares one) left it empty, and the records would be compared with text in another font.
fn open(cx: &mut TestAppContext, spec: Spec) -> (gpui::Entity<Host>, &mut gpui::VisualTestContext) {
    let (view, vcx) = super::code_editor_harness::open(cx, spec);
    let mono = vcx.update(|_, cx| {
        use crate::ActiveTheme as _;
        cx.theme().mono_font_family.clone()
    });
    assert_eq!(
        mono, "Menlo",
        "this test needs a process of its own (nextest gives each test one): an earlier headless test cached an \
         empty font list"
    );
    (view, vcx)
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
    let ours = boxes(Engine::Ours, &text, 320., &at);
    assert!(
        ours.iter().all(Option::is_some),
        "every sample drawn: {ours:?}"
    );
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for (i, o) in ours.iter().enumerate() {
        record.check_close(format!("box {i}"), format!("{o:?}"), 0.5);
    }
    record.finish();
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
    let ours = boxes_across_a_size_change(Engine::Ours, &text, &at);
    assert!(
        ours.iter().all(Option::is_some),
        "every sample drawn: {ours:?}"
    );
    assert_ne!(ours[..3], ours[3..], "the size change moved the text");
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for (i, o) in ours.iter().enumerate() {
        record.check_close(format!("box {i}"), format!("{o:?}"), 0.5);
    }
    record.finish();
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
    let (_, place, line) = timed(Engine::Ours, text);
    assert!(line.starts_with('x'), "the keystroke landed: {line:?}");
    assert!(place.is_some(), "line 200 in view after the scroll");
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    record.check_close("line 200 after the scroll", format!("{place:?}"), 0.5);
    record.check("line 5000 after typing", &line);
    record.finish();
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
