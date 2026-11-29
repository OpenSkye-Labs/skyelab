//! Own UI kit, stage 8g-1, criterion 1: our window text selection behaves as gpui-base's, side by side. Each row of
//! the table runs once on a page of gpui-base's `SelectableText` and once on the same page of ours, at the app's
//! 14 px rem, and compares what is selected and what Cmd-C copies.

use super::selection_rig::{
    at, click, column, copy, drag, ours, ours_selected, theirs_at, theirs_selected, window,
};
use gpui::{
    AnyElement, IntoElement as _, ParentElement as _, Styled as _, TestAppContext,
    VisualTestContext, px,
};

const ONE: &str = "Alpha beta_gamma, delta. Epsilon";
const TWO: &str = "Second text here";
const WRAPPED: &str = "A paragraph long enough to wrap onto three lines in this narrow column, \
                       so drags across its line ends and a triple click show the line rule.";

#[derive(Clone, Copy)]
enum Step {
    /// From (item, fx, fy) to (item, fx, fy).
    Drag(usize, f32, f32, usize, f32, f32),
    /// At (item, fx, fy), clicks in a row, shift held.
    Click(usize, f32, f32, usize, bool),
}

const IDS: [&str; 3] = ["one", "two", "wrapped"];

const ROWS: &[(&str, &[Step])] = &[
    (
        "drag inside one line",
        &[Step::Drag(0, 0.05, 0.5, 0, 0.6, 0.5)],
    ),
    (
        "drag across two texts",
        &[Step::Drag(0, 0.3, 0.5, 1, 0.5, 0.5)],
    ),
    (
        "drag across wrapped lines",
        &[Step::Drag(2, 0.1, 0.15, 2, 0.9, 0.85)],
    ),
    (
        "drag past a line's end",
        &[Step::Drag(0, 0.5, 0.5, 0, 1.3, 0.5)],
    ),
    (
        "drag past a wrapped line's end",
        &[Step::Drag(2, 0.3, 0.15, 2, 1.3, 0.5)],
    ),
    (
        "drag from the margin into text",
        &[Step::Drag(0, -0.03, 0.5, 0, 0.4, 0.5)],
    ),
    ("drag backwards", &[Step::Drag(1, 0.8, 0.5, 0, 0.2, 0.5)]),
    (
        "shift-click after a drag",
        &[
            Step::Drag(0, 0.1, 0.5, 0, 0.3, 0.5),
            Step::Click(1, 0.5, 0.5, 1, true),
        ],
    ),
    (
        "shift-click before the anchor",
        &[
            Step::Drag(1, 0.4, 0.5, 1, 0.7, 0.5),
            Step::Click(0, 0.2, 0.5, 1, true),
        ],
    ),
    (
        "double-click a word",
        &[Step::Click(0, 0.08, 0.5, 2, false)],
    ),
    (
        "double-click a snake_case word",
        &[Step::Click(0, 0.35, 0.5, 2, false)],
    ),
    (
        "double-click punctuation",
        &[Step::Click(0, 0.525, 0.5, 2, false)],
    ),
    (
        "triple-click a wrapped line",
        &[Step::Click(2, 0.5, 0.5, 3, false)],
    ),
    ("plain click", &[Step::Click(0, 0.3, 0.5, 1, false)]),
    (
        "a click after a drag",
        &[
            Step::Drag(0, 0.1, 0.5, 0, 0.6, 0.5),
            Step::Click(1, 0.5, 0.5, 1, false),
        ],
    ),
];

fn page(engine: fn(u64, &'static str, &'static str) -> AnyElement) -> impl Fn() -> AnyElement {
    move || {
        column(vec![
            engine(0, IDS[0], ONE),
            engine(1, IDS[1], TWO),
            gpui::div()
                .w(px(220.))
                .child(engine(2, IDS[2], WRAPPED))
                .into_any_element(),
        ])
    }
}

fn run(vcx: &mut VisualTestContext, steps: &[Step]) {
    for step in steps {
        match *step {
            Step::Drag(a, ax, ay, b, bx, by) => {
                let (from, to) = (at(vcx, IDS[a], ax, ay), at(vcx, IDS[b], bx, by));
                drag(vcx, from, to);
            }
            Step::Click(a, ax, ay, count, shift) => {
                let p = at(vcx, IDS[a], ax, ay);
                click(vcx, p, count, shift);
            }
        }
    }
}

#[gpui::test]
fn every_row_selects_and_copies_what_gpui_base_does(cx: &mut TestAppContext) {
    let mut differ = Vec::new();
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for (name, steps) in ROWS {
        let build = page(theirs_at);
        let vcx = window(cx, move |_, _| build());
        run(vcx, steps);
        let reference = (theirs_selected(vcx), copy(vcx));
        record.check(name, format!("{reference:?}"));
        assert!(
            ours_selected(vcx).is_empty(),
            "{name}: gpui-base's page selected nothing of ours"
        );

        let build = page(|_, id, text| ours(id, text));
        let vcx = window(cx, move |_, _| build());
        run(vcx, steps);
        let got = (ours_selected(vcx), copy(vcx));
        if got != reference {
            differ.push(format!("{name}: theirs {reference:?}, ours {got:?}"));
        }
    }
    assert!(
        differ.is_empty(),
        "rows that differ:\n{}",
        differ.join("\n")
    );
    record.finish();
}

#[gpui::test]
fn the_table_selects_something(cx: &mut TestAppContext) {
    // A table where gpui-base selects nothing proves nothing: most rows must select text in theirs.
    let mut empty = Vec::new();
    for (name, steps) in ROWS {
        let build = page(theirs_at);
        let vcx = window(cx, move |_, _| build());
        run(vcx, steps);
        if theirs_selected(vcx).trim().is_empty() {
            empty.push(*name);
        }
    }
    assert!(
        empty
            .iter()
            .all(|n| n.contains("plain click") || n.contains("a click after")),
        "rows that selected nothing in gpui-base's: {empty:?}"
    );
}
