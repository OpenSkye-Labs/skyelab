//! Own UI kit, stage 6b, criterion 5: our multi-line field lays out where gpui-component's `Textarea` did, at the
//! app's 14 px rem: the same box (auto-grow from the minimum rows to the maximum), the same rows and wrap points,
//! the same caret place, small and default size, enabled and disabled, and the same scrolling past the maximum.

use super::text_area_harness::{Engine, Spec, bounds_of, box_bounds, open, to_end, to_start};
use gpui::{Bounds, Pixels, TestAppContext, point};

fn lines(n: usize) -> String {
    (1..=n)
        .map(|i| format!("line {i}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Each case's text: empty, short and long, wrapping, a long word, runs of spaces.
fn texts() -> Vec<String> {
    vec![
        String::new(),
        lines(1),
        lines(3),
        lines(6),
        lines(10),
        "a paragraph long enough to wrap onto three rows at two hundred pixels, and a little more"
            .into(),
        format!("x {} y", "w".repeat(60)),
        "one        two\n\n  three".into(),
    ]
}

/// The places a test compares, relative to the box: every line's first and last character, a selection over two
/// rows and the caret at the end.
fn places(text: &str) -> Vec<std::ops::Range<usize>> {
    // An empty field has no text to place (theirs answers its element origin): its box is compared. Theirs lays
    // out only the rows in view, so places past the sixth row (the maximum) are left out.
    let in_view = text.split('\n').count() <= 6;
    let mut out = if text.is_empty() || !in_view {
        vec![]
    } else {
        std::iter::once(text.len()..text.len()).collect()
    };
    let mut start = 0;
    for line in text.split('\n').take(6) {
        if !line.is_empty() {
            out.push(start..start + 1);
            out.push(start + line.len() - 1..start + line.len());
        }
        start += line.len() + 1;
    }
    if text.len() > 6 && in_view {
        out.push(2..text.len() - 2);
    }
    out
}

fn relative(b: Bounds<Pixels>, to: Bounds<Pixels>) -> Bounds<Pixels> {
    Bounds::new(point(b.left() - to.left(), b.top() - to.top()), b.size)
}

/// The box and every place, for `engine` drawing `text`.
fn layout(
    cx: &mut TestAppContext,
    engine: Engine,
    text: &str,
    width: f32,
    small: bool,
    disabled: bool,
) -> (Bounds<Pixels>, Vec<Bounds<Pixels>>) {
    let mut spec = Spec::new(engine, text);
    spec.width = width;
    spec.small = small;
    spec.disabled = disabled;
    spec.placeholder = "Leave a comment";
    let (view, vcx) = open(cx, spec);
    vcx.simulate_keystrokes(to_start());
    let whole = box_bounds(vcx);
    let at = places(text)
        .into_iter()
        .map(|r| relative(bounds_of(&view, vcx, r), whole))
        .collect();
    (whole, at)
}

#[gpui::test]
fn the_box_rows_and_caret_are_theirs(cx: &mut TestAppContext) {
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for width in [200., 420.] {
        for small in [true, false] {
            for (i, text) in texts().iter().enumerate() {
                for disabled in [false, true].into_iter().take(if i == 2 { 2 } else { 1 }) {
                    let (theirs_box, theirs) =
                        layout(cx, Engine::Theirs, text, width, small, disabled);
                    let (ours_box, ours) = layout(cx, Engine::Ours, text, width, small, disabled);
                    let case = format!("{width} px, small {small}, disabled {disabled}, {text:?}");
                    assert!(
                        theirs_box.size.height > Pixels::ZERO,
                        "theirs is drawn: {case}"
                    );
                    assert_eq!(ours_box.size, theirs_box.size, "box: {case}");
                    assert_eq!(ours, theirs, "places: {case}");
                    record.check(format!("box: {case}"), format!("{:?}", theirs_box.size));
                    record.check(format!("places: {case}"), format!("{theirs:?}"));
                }
            }
        }
    }
    record.finish();
}

#[gpui::test]
fn past_the_maximum_it_scrolls_to_the_caret_as_theirs(cx: &mut TestAppContext) {
    let text = lines(10);
    for engine in [Engine::Theirs, Engine::Ours] {
        let (view, vcx) = open(cx, Spec::new(engine, &text));
        vcx.simulate_keystrokes(to_start());
        let first = bounds_of(&view, vcx, 0..1);
        // Places are from the top of the rows in view; six rows show (the maximum).
        let shown = first.size.height * 6.;
        vcx.simulate_keystrokes(to_end());
        let caret = bounds_of(&view, vcx, text.len()..text.len());
        assert!(
            caret.top() >= Pixels::ZERO && caret.bottom() <= shown,
            "{engine:?}: caret {caret:?} inside the {shown:?} in view"
        );
        vcx.simulate_keystrokes(to_start());
        assert_eq!(
            bounds_of(&view, vcx, 0..1),
            first,
            "{engine:?}: back at the top"
        );
    }
}
