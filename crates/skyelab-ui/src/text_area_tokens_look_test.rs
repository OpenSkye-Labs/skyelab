//! Own UI kit, stage 6c-1 (.agent/plans/2026-11-29-own-ui-kit-composer-6c1.md), criterion 4: chips lay out where
//! gpui-base put its inline tokens, at the app's 14 px rem: the same box, each chip element at the same place and
//! size (one that doesn't fit the row's end wraps whole, one wider than the row is clamped), the text around them,
//! the caret at their edges, and the renderer told the same things. Our selection skips
//! the chips.

use super::text_area_tokens_harness::{
    Chip, Engine, Spec, Told, bounds_of, box_bounds, open, ours, select, told,
};
use gpui::{Bounds, Pixels, TestAppContext, point};
use std::{collections::BTreeMap, ops::Range};

struct Case {
    text: String,
    chips: Vec<Chip>,
}

fn cases() -> Vec<Case> {
    let wide = format!("@{}", "x".repeat(80));
    vec![
        // At the start, then text on the same row.
        Case {
            text: "@start then some text after it".into(),
            chips: vec![(0, 6)],
        },
        // Mid-row, followed by text.
        Case {
            text: "open @src/lib.rs and more".into(),
            chips: vec![(5, 16)],
        },
        // Two side by side.
        Case {
            text: "x @aa@bb y".into(),
            chips: vec![(2, 5), (5, 8)],
        },
        // One that doesn't fit at the first row's end at 200 px.
        Case {
            text: "aaaa bbbb cccc dddd @wrapping/chip/here tail".into(),
            chips: vec![(20, 39)],
        },
        // A label wider than the row.
        Case {
            chips: vec![(2, 2 + wide.len())],
            text: format!("a {wide} b"),
        },
    ]
}

fn relative(b: Bounds<Pixels>, to: Bounds<Pixels>) -> Bounds<Pixels> {
    Bounds::new(point(b.left() - to.left(), b.top() - to.top()), b.size)
}

/// The text runs between chips, as byte ranges.
fn runs(case: &Case) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut at = 0;
    for &(start, end) in &case.chips {
        if at < start {
            out.push(at..start);
        }
        at = end;
    }
    if at < case.text.len() {
        out.push(at..case.text.len());
    }
    out
}

fn utf16(text: &str, byte: usize) -> usize {
    text[..byte].encode_utf16().count()
}

#[derive(Debug, PartialEq)]
struct Layout {
    size: gpui::Size<Pixels>,
    chips: Vec<Bounds<Pixels>>,
    chars: Vec<Bounds<Pixels>>,
    carets: Vec<Bounds<Pixels>>,
    told: BTreeMap<usize, Told>,
}

fn layout(cx: &mut TestAppContext, engine: Engine, case: &Case, width: f32) -> Layout {
    let mut spec = Spec::new(engine, &case.text, &case.chips);
    spec.width = width;
    let (view, vcx) = open(cx, spec);
    let whole = box_bounds(vcx);
    let chips = case
        .chips
        .iter()
        .map(|&(start, _)| {
            let b = vcx
                .debug_bounds(Box::leak(format!("chip-{start}").into_boxed_str()))
                .unwrap_or_else(|| panic!("{engine:?} draws chip {start}"));
            relative(b, whole)
        })
        .collect();
    let t = &case.text;
    let chars = runs(case)
        .into_iter()
        .flat_map(|r| {
            let (a, b) = (utf16(t, r.start), utf16(t, r.end));
            [a..a + 1, b - 1..b]
        })
        .map(|r| bounds_of(&view, vcx, r))
        .collect();
    let carets = case
        .chips
        .iter()
        .flat_map(|&(start, end)| [start, end])
        .map(|at| {
            let u = utf16(t, at);
            bounds_of(&view, vcx, u..u)
        })
        .collect();
    // A selection over the first chip and one character on each side.
    let (start, end) = case.chips[0];
    select(&view, vcx, start.saturating_sub(1)..(end + 1).min(t.len()));
    let told = told(&view, vcx);
    if engine == Engine::Ours {
        let input = ours(&view, vcx);
        let boxes = input.read_with(vcx, |i, _| i.selection_boxes());
        let chip = vcx
            .debug_bounds(Box::leak(format!("chip-{start}").into_boxed_str()))
            .expect("the chip is drawn");
        assert!(!boxes.is_empty(), "the selection is drawn");
        // The chip's drawn box snaps to device pixels (half a pixel at 2x); the text doesn't.
        for b in &boxes {
            let o = b.intersect(&chip).size;
            let under = o.width > gpui::px(0.5) && o.height > gpui::px(0.5);
            assert!(!under, "selection {b:?} under the chip {chip:?}");
        }
        // The text on each side of the chip is filled.
        let origin = input.read_with(vcx, |i, _| i.text_bounds().expect("drawn").origin);
        let sides = [start.checked_sub(1), (end < t.len()).then_some(end)];
        let in_chip = |at: usize| case.chips.iter().any(|&(a, b)| a <= at && at < b);
        for at in sides.into_iter().flatten().filter(|&at| !in_chip(at)) {
            let u = utf16(t, at);
            let c = bounds_of(&view, vcx, u..u + 1).center();
            let c = gpui::point(c.x + origin.x, c.y + origin.y);
            assert!(
                boxes.iter().any(|b| b.contains(&c)),
                "byte {at} beside the chip is selected: {boxes:?}"
            );
        }
    }
    Layout {
        size: whole.size,
        chips,
        chars,
        carets,
        told,
    }
}

#[gpui::test]
fn chips_are_placed_as_theirs(cx: &mut TestAppContext) {
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for width in [200., 420.] {
        for case in cases() {
            let theirs = layout(cx, Engine::Theirs, &case, width);
            assert!(
                theirs.chips.iter().all(|b| b.size.width > Pixels::ZERO),
                "theirs draws its chips"
            );
            let ours = layout(cx, Engine::Ours, &case, width);
            assert_eq!(ours, theirs, "{width} px, {:?}", case.text);
            record.check(
                format!("{width} px, {:?}", case.text),
                format!("{theirs:?}"),
            );
        }
    }
    record.finish();
}

#[gpui::test]
fn a_field_without_chips_draws_no_chip(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, "plain text", &[]));
    assert!(
        told(&view, vcx).is_empty(),
        "no renderer call without tokens"
    );
}
