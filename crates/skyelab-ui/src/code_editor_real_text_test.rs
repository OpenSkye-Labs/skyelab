//! Own UI kit, stage 6d-1, criteria 2 and 7 on real fonts (macOS only). `#[gpui::test]` lays text out with GPUI's
//! no-op text system, where every character is equally wide, so summed widths always equal shaping there. These tests
//! build the context on the platform's own text system (CoreText, the theme's Menlo) instead:
//! - layout: each sampled character's window box is within half a pixel of where the reference editor (frozen in
//!   stage 8j-1, `tests/frozen/macos/`) drew it, for a wrapped ASCII line, tab stops, and wrapped lines of accented
//!   letters, CJK and emoji (measured, not summed), and again after the code font size changes in the open window
//!   (Settings → Appearance);
//! - large files: after scrolling 200 lines and typing at line 5,000 of a 10,000-line and a 1 MB file, the scroll and
//!   the keystroke land where the reference's did. Their speed was compared with the reference's run beside ours;
//!   now `keystrokes_and_scrolls_do_not_grow_with_the_file` holds how a 1 MB file's times grow over a 10 KB file's.
//!
//! The records come from CoreText and this Mac's fonts (Menlo, and the CJK and emoji fallbacks).

use super::code_editor_harness::{
    Engine, Field, Host, Spec, bounds_of, box_bounds, caret_line, code_lines, go_to_line, value,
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

/// One run's timings (open, scroll, type), where line 200 sits after the scroll, and line `at` after typing on it.
type Run = ([Duration; 3], Option<Bounds<Pixels>>, String);

fn timed(engine: Engine, text: &str, at: usize, language: &'static str, height: f32) -> Run {
    let mut cx = real_text();
    cx.executor().allow_parking();
    let out = {
        let mut spec = Spec::new(engine, "");
        spec.language = language;
        spec.height = height;
        let (view, vcx) = open(&mut cx, spec);
        // Loading the file into the open editor, and its first frame: the window's own setup is the same for any
        // file, so it stays out of the time.
        let started = Instant::now();
        let field = view.read_with(vcx, |h, _| h.field.clone_handle());
        vcx.update(|window, cx| match field {
            Field::Ours(i) => i.update(cx, |i, cx| {
                i.set_value(text, window, cx);
                i.set_cursor_line(0, window, cx);
            }),
        });
        vcx.run_until_parked();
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
        go_to_line(&view, vcx, at);
        let started = Instant::now();
        vcx.simulate_keystrokes("x");
        vcx.run_until_parked();
        let typed = started.elapsed();
        assert_eq!(caret_line(&view, vcx), at, "{engine:?} typed on line {at}");
        let line = value(&view, vcx)
            .lines()
            .nth(at)
            .unwrap_or_default()
            .to_owned();
        ([opened, scrolled, typed], place, line)
    };
    done(cx);
    out
}

pub(super) fn no_slower(text: &str) {
    let (_, place, line) = timed(Engine::Ours, text, 5000, "rs", 320.);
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

/// The best of ten runs' (open, scroll, type) times on each of `texts`, typing on its line: the runs alternate
/// between the texts after one warm-up each, so process-wide caches (fonts, glyphs) warmed by the first run favor
/// neither.
pub(super) fn best_times<const N: usize>(texts: [(&str, usize); N]) -> [[Duration; 3]; N] {
    let mut best = [[Duration::MAX; 3]; N];
    for round in 0..11 {
        for (n, (text, at)) in texts.iter().enumerate() {
            let (times, _, line) = timed(Engine::Ours, text, *at, "", 40.);
            assert!(line.starts_with('x'), "the keystroke landed: {line:?}");
            if round > 0 {
                for (b, t) in best[n].iter_mut().zip(times) {
                    *b = (*b).min(t);
                }
            }
        }
    }
    best
}

/// Speed without a reference to race: the same load, five-wheel scroll and keystroke on about 10 KB and on 1 MB of
/// code (100x the text), as plain text (with a language, a file under 64 KB re-parses on every edit and a larger one
/// in the background, so the sizes would time different work), in a two-row box, so drawing the rows in view (fixed
/// work) doesn't hide what grows. Both sizes slow down alike on a loaded machine, so a ratio of their times holds
/// where a time would not. Each bound sits between what our editor does and the bug it guards against (a dev Mac,
/// best of ten):
/// - a keystroke: ours about 3x (the text is one string, so an insert moves its tail); with 9c0fdd04d's bug back
///   (every keystroke recounting every line's start and row) 9.4x; bound 5x;
/// - a scroll: ours about 2x, with the same bug 4.2x; bound 3x;
/// - loading the file may grow linearly (100x; ours about 30x, the first frame being fixed work) but not
///   quadratically: with each line's start shifting every earlier one, 320x; bound 200x.
#[test]
fn keystrokes_and_scrolls_do_not_grow_with_the_file() {
    let sized = |bytes: usize| {
        let mut text = code_lines(bytes / 20);
        text.truncate(text.floor_char_boundary(bytes));
        assert_eq!(text.len(), bytes, "code_lines makes over 20 bytes a line");
        text
    };
    let (small, big) = (sized(10 << 10), sized(1 << 20));
    let [s, b] = best_times([(&small, 300), (&big, 5_000)]);
    grows_within(s, b, [200., 3., 5.]);
}

/// Fails unless each of the big text's (load, scroll, keystroke) times is under its bound times the small text's.
pub(super) fn grows_within(s: [Duration; 3], b: [Duration; 3], bounds: [f64; 3]) {
    // A floor of 0.1 ms under the small run's times keeps a too-fast-to-measure run from turning noise into a ratio.
    let ratio = |i: usize| b[i].as_secs_f64() / s[i].as_secs_f64().max(1e-4);
    let over: Vec<String> = ["load", "scroll", "keystroke"]
        .into_iter()
        .zip(bounds)
        .enumerate()
        .filter(|&(i, (_, bound))| ratio(i) >= bound)
        .map(|(i, (what, bound))| {
            format!(
                "{what} took {:?} on 1 MB and {:?} on 10 KB: {:.1}x, over {bound}x",
                b[i],
                s[i],
                ratio(i)
            )
        })
        .collect();
    assert!(over.is_empty(), "{}", over.join("\n"));
}
