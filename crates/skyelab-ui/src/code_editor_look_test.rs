//! Own UI kit, stage 6d-1, criterion 2: our code editor lays text out where gpui-component's code editor did, at the
//! app's 14 px rem. Every sampled character's box in the window (as the input method reads it) must match theirs to
//! half a pixel, which pins the gutter's width for one- to four-digit line counts, the line height, tab stops, the
//! soft wrap and its continuation indent, and the scroll an "open at line" leaves. The colors a line is drawn in
//! come from the theme's highlight names.

use super::code_editor_harness::{
    Engine, Spec, bounds_of, code_lines, go_to_line, open, ours as our_input,
};
use gpui::{Bounds, Pixels, TestAppContext};

fn close(a: Bounds<Pixels>, b: Bounds<Pixels>) -> bool {
    let near = |x: Pixels, y: Pixels| (f32::from(x) - f32::from(y)).abs() <= 0.5;
    near(a.left(), b.left())
        && near(a.top(), b.top())
        && near(a.size.width, b.size.width)
        && near(a.size.height, b.size.height)
}

/// The window box of each UTF-16 offset in `at` (`None` when not drawn), after going to `line` when given.
fn boxes(
    cx: &mut TestAppContext,
    engine: Engine,
    text: &str,
    width: f32,
    line: Option<usize>,
    at: &[usize],
) -> Vec<Option<Bounds<Pixels>>> {
    let mut spec = Spec::new(engine, text);
    spec.width = width;
    let (view, vcx) = open(cx, spec);
    if let Some(line) = line {
        go_to_line(&view, vcx, line);
    }
    at.iter()
        .map(|&o| bounds_of(&view, vcx, o..o + 1))
        .collect()
}

fn same(cx: &mut TestAppContext, text: &str, width: f32, line: Option<usize>, at: &[usize]) {
    let theirs = boxes(cx, Engine::Theirs, text, width, line, at);
    let ours = boxes(cx, Engine::Ours, text, width, line, at);
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for (t, offset) in theirs.iter().zip(at) {
        record.check(format!("offset {offset}"), format!("{t:?}"));
    }
    record.finish();
    for ((o, t), offset) in ours.iter().zip(&theirs).zip(at) {
        match (o, t) {
            (Some(o), Some(t)) => assert!(
                close(*o, *t),
                "offset {offset} of a {}-line text: ours {o:?}, theirs {t:?}",
                text.lines().count()
            ),
            (None, None) => {}
            _ => panic!("offset {offset}: ours {o:?}, theirs {t:?}"),
        }
    }
}

/// The UTF-16 offset of `needle` in `text` (all ASCII here).
fn at(text: &str, needle: &str) -> usize {
    text.find(needle).expect("in the text")
}

#[gpui::test]
fn short_code_with_a_tab_and_a_wrapped_line_lands_where_theirs_did(cx: &mut TestAppContext) {
    let wrapped = (0..30)
        .map(|i| format!("word{i}"))
        .collect::<Vec<_>>()
        .join(" ");
    let text = format!("fn main() {{\n\tlet tab = 1;\n    let w = \"{wrapped}\";\n}}\n");
    let points = [
        0,
        at(&text, "main"),
        at(&text, "let tab"),
        at(&text, "tab ="),
        at(&text, "let w"),
        at(&text, "word10"),
        at(&text, "word29"),
        text.len() - 2,
    ];
    same(cx, &text, 320., None, &points);
}

#[gpui::test]
fn the_gutter_grows_with_the_line_count(cx: &mut TestAppContext) {
    for n in [9, 99, 1000] {
        let text = code_lines(n);
        same(
            cx,
            &text,
            480.,
            None,
            &[0, at(&text, "f0"), at(&text, "text 1")],
        );
    }
}

#[gpui::test]
fn opening_at_a_line_scrolls_where_theirs_did(cx: &mut TestAppContext) {
    let text = code_lines(2000);
    let line = |n: usize| {
        text.match_indices('\n')
            .nth(n - 1)
            .map_or(0, |(i, _)| i + 1)
    };
    for target in [0, 10, 500, 1999] {
        let points = [line(target.max(1)), line(target.max(1)) + 4, text.len() - 1];
        same(cx, &text, 480., Some(target), &points);
    }
}

#[gpui::test]
fn a_line_draws_in_the_theme_s_highlight_names(cx: &mut TestAppContext) {
    let text = "fn add(a: u32) -> u32 {\n    let s = \"x\"; // sum\n}\n";
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, text));
    let input = our_input(&view, vcx);
    let names = input.read_with(vcx, |i, _| i.painted_spans(1));
    let name_at = |needle: &str| {
        let line = text.lines().nth(1).expect("line 1");
        let start = line.find(needle).expect("in line 1");
        names
            .iter()
            .find(|(r, _)| r.contains(&start))
            .map(|(_, n)| *n)
    };
    assert_eq!(name_at("let"), Some("keyword"));
    assert_eq!(name_at("\"x\""), Some("string"));
    assert_eq!(name_at("// sum"), Some("comment"));
}
