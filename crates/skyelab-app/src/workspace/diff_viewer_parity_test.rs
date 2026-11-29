//! Own UI kit, stage 8g-2, criterion 1: the diff viewer on our selection (`ui::selection`) selects, paints, copies
//! and exposes what it did on gpui-base's (`DiffViewer::reference_engine`, kept for this test until 8j), row by row.
//! Each row runs the same gestures on both, each in a window of its own, and compares the copied text, the painted
//! selection of every line in view, the first line in view and the a11y tree.

use super::changes_model::LineKind;
use super::diff_view::Line;
use super::diff_viewer::DiffViewer;
use crate::ui::{self, ActiveTheme as _};
use gpui::{
    AppContext as _, ClipboardItem, Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext,
    VisualTestContext, point, px, size,
};
use crate::ui::test_support::reference::snapshots;
use std::time::Duration;

const COPY: &str = if cfg!(target_os = "macos") {
    "cmd-c"
} else {
    "ctrl-c"
};
const ALL: &str = if cfg!(target_os = "macos") {
    "cmd-a"
} else {
    "ctrl-a"
};

/// 2,000 lines: code with punctuation, a tab line, a wide character and one line that wraps.
fn long() -> Vec<Line> {
    let mut lines: Vec<Line> = (1..=2_000u32)
        .map(|i| {
            (
                None,
                Some(i),
                LineKind::Added,
                format!("fn line_{i}(a: u8) {{}}"),
            )
        })
        .collect();
    lines[5].3 = "\tlet x =\t\"é\";".to_owned();
    lines[6].3 = "word ".repeat(60);
    lines[7].2 = LineKind::Removed;
    lines
}

fn short() -> Vec<Line> {
    long().into_iter().take(5).collect()
}

#[derive(Clone, Copy, Debug)]
enum At {
    /// Fraction `.1` across line `.0`'s drawn text, at its middle.
    Text(usize, f32),
    /// Left of line `.0`'s text, in its gutter.
    Gutter(usize),
    /// Right of the end of line `.0`.
    PastEnd(usize),
    /// Under the last line of a short diff.
    Below(usize),
    /// Past the viewer's bottom edge, outside it.
    PastBottom,
    /// Above the viewer's top edge, outside it.
    PastTop,
    /// Fraction `.1` across the `.0`th line in view.
    InView(usize, f32),
    /// Just inside the viewer's bottom edge, where a drag auto-scrolls.
    NearBottom,
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Drag(At, At),
    Click(At, usize, bool),
    /// Press at `.0`, move to `.1`, hold one second (auto-scroll), release there.
    Hold(At, At),
    /// Press at `.0`, move to `.1`, turn the wheel `.2` rows down, move to `.1` again, release.
    WheelMidDrag(At, At, f32),
    /// The `.2`th press of a click at `.0` held, moved to `.1`, two wheel turns of 15 rows a frame apart, released
    /// with no move after them.
    HeldWheel(At, At, usize),
    Keys(&'static str),
    Clear,
}

use At::*;
use Step::*;

const ROWS: &[(&str, bool, &[Step])] = &[
    (
        "drag inside one line",
        true,
        &[Drag(Text(2, 0.2), Text(2, 0.7))],
    ),
    (
        "drag across rows",
        true,
        &[Drag(Text(1, 0.3), Text(4, 0.5))],
    ),
    ("drag upward", true, &[Drag(Text(4, 0.5), Text(1, 0.3))]),
    (
        "drag past a line's end",
        true,
        &[Drag(Text(1, 0.3), PastEnd(3))],
    ),
    (
        "drag from the gutter",
        true,
        &[Drag(Gutter(1), Text(3, 0.5))],
    ),
    (
        "drag from past a line's end",
        true,
        &[Drag(PastEnd(1), Text(3, 0.5))],
    ),
    (
        "drag within the gutter",
        true,
        &[Drag(Gutter(1), Gutter(3))],
    ),
    (
        "drag from below the last row",
        false,
        &[Drag(Below(4), Text(2, 0.5))],
    ),
    (
        "drag across the tab line",
        true,
        &[Drag(Text(4, 0.5), Text(5, 0.6))],
    ),
    (
        "drag across the wrapped line",
        true,
        &[Drag(Text(6, 0.1), Text(6, 0.9))],
    ),
    (
        "drag then shift-click",
        true,
        &[
            Drag(Text(1, 0.3), Text(2, 0.5)),
            Click(Text(9, 0.4), 1, true),
        ],
    ),
    (
        "shift-click above the anchor",
        true,
        &[
            Drag(Text(4, 0.3), Text(4, 0.6)),
            Click(Text(1, 0.4), 1, true),
        ],
    ),
    (
        "double-click a word",
        true,
        &[Click(Text(2, 0.35), 2, false)],
    ),
    (
        "double-click punctuation",
        true,
        &[Click(Text(2, 0.97), 2, false)],
    ),
    ("triple-click", true, &[Click(Text(2, 0.5), 3, false)]),
    (
        "double-click then drag",
        true,
        &[
            Click(Text(2, 0.35), 2, false),
            Drag(Text(2, 0.35), Text(4, 0.5)),
        ],
    ),
    (
        "a click after a drag",
        true,
        &[
            Drag(Text(1, 0.3), Text(4, 0.5)),
            Click(Text(9, 0.5), 1, false),
        ],
    ),
    (
        "select all",
        true,
        &[Click(Text(0, 0.5), 1, false), Keys(ALL)],
    ),
    (
        "select all then a click",
        true,
        &[
            Click(Text(0, 0.5), 1, false),
            Keys(ALL),
            Click(Text(3, 0.5), 1, false),
        ],
    ),
    (
        "a drag, then End scrolls it away",
        true,
        &[Drag(Text(0, 0.0), Text(3, 0.6)), Keys("end")],
    ),
    (
        "a double-click, then End scrolls it away",
        true,
        &[Click(Text(2, 0.35), 2, false), Keys("end")],
    ),
    (
        "a triple-click, then End scrolls it away",
        true,
        &[Click(Text(2, 0.5), 3, false), Keys("end")],
    ),
    (
        "a double-click and drag, then End scrolls it away",
        true,
        &[Click(Text(2, 0.35), 2, false), Drag(Text(2, 0.35), Text(4, 0.5)), Keys("end")],
    ),
    (
        "a drag held still under the wheel",
        true,
        &[HeldWheel(Text(1, 0.3), Text(3, 0.5), 1)],
    ),
    (
        "a drag out past the top edge after Page Down",
        true,
        &[Keys("pagedown pagedown"), Drag(InView(4, 0.5), PastTop)],
    ),
    (
        "a drag held past the bottom edge",
        true,
        &[Hold(Text(1, 0.3), PastBottom)],
    ),
    (
        "a drag held inside the bottom edge",
        true,
        &[Hold(Text(1, 0.3), NearBottom)],
    ),
    (
        "the wheel mid-drag",
        true,
        &[WheelMidDrag(Text(1, 0.3), Text(3, 0.5), 30.)],
    ),
    (
        "clear after a drag",
        true,
        &[Drag(Text(1, 0.3), Text(4, 0.5)), Clear],
    ),
];

fn open(
    cx: &mut TestAppContext,
    lines: Vec<Line>,
    ours: bool,
) -> (Entity<DiffViewer>, &mut VisualTestContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        ui::install_theme(cx).expect("the bundled themes parse");
        ui::bind_keys(cx);
        super::diff_viewer::bind_keys(cx);
    });
    let v = cx.update(|cx| {
        cx.new(|cx| match ours {
            true => DiffViewer::new("/r/src/big.rs", lines, Vec::new(), cx),
            false => DiffViewer::reference_engine("/r/src/big.rs", lines, Vec::new(), cx),
        })
    });
    let content = v.clone();
    let (_, vcx) =
        cx.add_window_view(move |window, cx| ui::window_root(content.clone().into(), window, cx));
    vcx.simulate_resize(size(px(900.), px(600.)));
    vcx.update(|window, cx| window.set_rem_size(cx.theme().font_size));
    vcx.run_until_parked();
    (v, vcx)
}

fn text(vcx: &mut VisualTestContext, ix: usize) -> Option<gpui::Bounds<Pixels>> {
    vcx.debug_bounds(Box::leak(format!("diff-viewer-text-{ix}").into_boxed_str()))
}

fn place(vcx: &mut VisualTestContext, v: &Entity<DiffViewer>, at: At) -> Point<Pixels> {
    let t = |vcx: &mut VisualTestContext, ix| {
        text(vcx, ix).unwrap_or_else(|| panic!("control: line {ix} is drawn"))
    };
    match at {
        Text(ix, f) => {
            let b = t(vcx, ix);
            // The middle of the first visual row, so a wrapped line is hit on its first row.
            point(
                b.left() + b.size.width * f,
                b.top() + px(super::diff_view::ROW_H / 2.),
            )
        }
        Gutter(ix) => {
            let b = t(vcx, ix);
            point(b.left() - px(6.), b.center().y)
        }
        PastEnd(ix) => {
            let b = t(vcx, ix);
            point(b.right() + px(40.), b.center().y)
        }
        Below(ix) => {
            let b = t(vcx, ix);
            point(b.left() + px(4.), b.bottom() + px(30.))
        }
        PastTop => {
            let view = v.read_with(vcx, |v, _| v.list().viewport_bounds());
            point(view.center().x, view.top() - px(20.))
        }
        InView(k, f) => {
            let first = first_in_view(vcx).expect("control: a line is in view");
            place(vcx, v, Text(first + k, f))
        }
        PastBottom => {
            let view = v.read_with(vcx, |v, _| v.list().viewport_bounds());
            point(view.center().x, view.bottom() + px(20.))
        }
        NearBottom => {
            let view = v.read_with(vcx, |v, _| v.list().viewport_bounds());
            point(view.center().x, view.bottom() - px(4.))
        }
    }
}

fn down(vcx: &mut VisualTestContext, at: Point<Pixels>, count: usize, shift: bool) {
    let modifiers = Modifiers {
        shift,
        ..Modifiers::none()
    };
    vcx.simulate_event(gpui::MouseDownEvent {
        button: MouseButton::Left,
        position: at,
        modifiers,
        click_count: count,
        first_mouse: false,
    });
}

fn up(vcx: &mut VisualTestContext, at: Point<Pixels>, count: usize) {
    vcx.simulate_event(gpui::MouseUpEvent {
        button: MouseButton::Left,
        position: at,
        modifiers: Modifiers::none(),
        click_count: count,
    });
}

fn run(vcx: &mut VisualTestContext, v: &Entity<DiffViewer>, steps: &[Step]) {
    for step in steps {
        match *step {
            Drag(a, b) => {
                let (a, b) = (place(vcx, v, a), place(vcx, v, b));
                down(vcx, a, 1, false);
                vcx.simulate_mouse_move(b, MouseButton::Left, Modifiers::none());
                up(vcx, b, 1);
            }
            Click(a, n, shift) => {
                let a = place(vcx, v, a);
                for count in 1..=n {
                    down(vcx, a, count, shift);
                    up(vcx, a, count);
                }
            }
            Hold(a, b) => {
                let (a, b) = (place(vcx, v, a), place(vcx, v, b));
                down(vcx, a, 1, false);
                vcx.simulate_mouse_move(b, MouseButton::Left, Modifiers::none());
                for _ in 0..60 {
                    vcx.executor().advance_clock(Duration::from_millis(16));
                    vcx.run_until_parked();
                }
                up(vcx, b, 1);
            }
            HeldWheel(a, b, clicks) => {
                let (a, b) = (place(vcx, v, a), place(vcx, v, b));
                for count in 1..clicks {
                    down(vcx, a, count, false);
                    up(vcx, a, count);
                }
                down(vcx, a, clicks, false);
                vcx.simulate_mouse_move(b, MouseButton::Left, Modifiers::none());
                vcx.run_until_parked();
                for _ in 0..2 {
                    vcx.simulate_event(gpui::ScrollEvent {
                        position: b,
                        delta: gpui::ScrollDelta::Lines(point(0., -15.)),
                        ..Default::default()
                    });
                    vcx.run_until_parked();
                }
                up(vcx, b, clicks);
            }
            WheelMidDrag(a, b, rows) => {
                let (a, b) = (place(vcx, v, a), place(vcx, v, b));
                down(vcx, a, 1, false);
                vcx.simulate_mouse_move(b, MouseButton::Left, Modifiers::none());
                vcx.simulate_event(gpui::ScrollEvent {
                    position: b,
                    delta: gpui::ScrollDelta::Lines(point(0., -rows)),
                    ..Default::default()
                });
                vcx.run_until_parked();
                vcx.simulate_mouse_move(b, MouseButton::Left, Modifiers::none());
                up(vcx, b, 1);
            }
            Keys(keys) => vcx.simulate_keystrokes(keys),
            Clear => super::markdown_select_parity_test::clear(vcx),
        }
        vcx.run_until_parked();
    }
}

/// The columns of each line in view its selection-colored quad covers, from the frame's quads.
fn painted(
    vcx: &mut VisualTestContext,
    v: &Entity<DiffViewer>,
    lines: usize,
) -> Vec<(usize, std::ops::Range<usize>)> {
    vcx.update(|window, _| window.refresh());
    vcx.run_until_parked();
    let (quads, scale, color) = vcx.update(|window, cx| {
        (
            window.painted_quads(),
            window.scale_factor(),
            cx.theme().selection,
        )
    });
    let mut out = Vec::new();
    for ix in 0..lines {
        let Some(t) = text(vcx, ix) else { continue };
        let (left, right) = (f32::from(t.left()) * scale, f32::from(t.right()) * scale);
        let (top, bottom) = (f32::from(t.top()) * scale, f32::from(t.bottom()) * scale);
        let chars = v
            .read_with(vcx, |v, _| v.drawn_text(ix).chars().count())
            .max(1);
        for q in quads
            .iter()
            .filter(|q| q.background.as_solid() == Some(color))
        {
            let (l, tp) = (q.bounds.origin.x.0, q.bounds.origin.y.0);
            let (r, b) = (l + q.bounds.size.width.0, tp + q.bounds.size.height.0);
            if tp >= top - 0.5 && b <= bottom + 0.5 && r > left && l < right {
                let column = |x: f32| ((x - left) / (right - left) * chars as f32).round() as usize;
                out.push((ix, column(l)..column(r)));
            }
        }
    }
    out
}

fn copied(vcx: &mut VisualTestContext) -> String {
    vcx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string("nothing copied".into())));
    vcx.simulate_keystrokes(COPY);
    vcx.update(|_, cx| cx.read_from_clipboard().and_then(|c| c.text()))
        .unwrap_or_default()
}

fn first_in_view(vcx: &mut VisualTestContext) -> Option<usize> {
    (0..2_000).find(|&ix| text(vcx, ix).is_some())
}

/// Sorted: snapshots come in no fixed order.
fn tree(vcx: &mut VisualTestContext) -> Vec<String> {
    let mut tree: Vec<String> = vcx
        .update(|window, _| snapshots(window))
        .iter()
        .map(|s| format!("{:?} {:?} {:?}", s.role(), s.label(), s.description()))
        .collect();
    tree.sort();
    tree
}

#[derive(Debug, PartialEq)]
struct Reading {
    first: Option<usize>,
    painted: Vec<(usize, std::ops::Range<usize>)>,
    copied: String,
    tree: Vec<String>,
}

fn reading(cx: &mut TestAppContext, long_diff: bool, steps: &[Step], ours: bool) -> Reading {
    let (v, vcx) = open(cx, if long_diff { long() } else { short() }, ours);
    run(vcx, &v, steps);
    let first = first_in_view(vcx);
    let painted = painted(vcx, &v, 2_000);
    let tree = tree(vcx);
    Reading {
        first,
        painted,
        copied: copied(vcx),
        tree,
    }
}

#[gpui::test]
fn every_row_selects_paints_and_copies_what_gpui_base_does(cx: &mut TestAppContext) {
    let mut differ = Vec::new();
    for (name, long_diff, steps) in ROWS {
        let theirs = reading(cx, *long_diff, steps, false);
        let ours = reading(cx, *long_diff, steps, true);
        super::markdown_draw_test::freeze(name, &theirs);
        if ours != theirs {
            differ.push(format!("{name}:\n  ours   {ours:?}\n  theirs {theirs:?}"));
        }
    }
    assert!(
        differ.is_empty(),
        "{} rows differ:\n{}",
        differ.len(),
        differ.join("\n")
    );
}

/// Each side runs the engine it says: after a drag, gpui-base's selection holds the reference's text and ours
/// holds ours, never the other way round (a `reference_engine` that built ours would make every row match).
#[gpui::test]
fn each_side_runs_its_own_engine(cx: &mut TestAppContext) {
    for ours in [false, true] {
        let (v, vcx) = open(cx, long(), ours);
        run(vcx, &v, &[Drag(Text(1, 0.3), Text(4, 0.5))]);
        let theirs_has = vcx.update(gpui_base::TextSelection::has_selection);
        let ours_has = vcx.update(ui::selection::has_selection);
        assert_eq!(
            (ours_has, theirs_has),
            (ours, !ours),
            "ours {ours}: (ours, gpui-base) hold"
        );
    }
}

/// The table is not vacuous: most rows select something on gpui-base.
#[gpui::test]
fn the_rows_select_something(cx: &mut TestAppContext) {
    let selecting = ROWS
        .iter()
        .filter(|(_, long_diff, steps)| {
            reading(cx, *long_diff, steps, false).copied != "nothing copied"
        })
        .count();
    assert!(
        selecting >= ROWS.len() - 4,
        "only {selecting} of {} rows selected text",
        ROWS.len()
    );
}

/// The one place ours differs on purpose: a double- or triple-click drag held while the wheel turns. gpui-base reads
/// the held word again from where it was drawn before the scroll, so its anchor jumps to whatever line now sits
/// there (the clicked word drops out of the selection); ours keeps the clicked unit. Both ends meet the pointer.
#[gpui::test]
fn a_multi_click_drag_under_the_wheel_keeps_its_unit(cx: &mut TestAppContext) {
    for (clicks, unit) in [(2, "line_3(a: u8) {}"), (3, "fn line_3(a: u8) {}")] {
        let at = if clicks == 2 { 0.35 } else { 0.5 };
        let steps = [HeldWheel(Text(2, at), Text(3, 0.5), clicks)];
        let (ours, theirs) = (
            reading(cx, true, &steps, true),
            reading(cx, true, &steps, false),
        );
        assert!(ours.copied.starts_with(unit), "{clicks} clicks: ours copied {:?}", ours.copied);
        assert!(!theirs.copied.contains("line_3("), "control: gpui-base's anchor jumps: {:?}", theirs.copied);
        let end = |r: &Reading| r.copied.lines().last().map(|l| l.chars().take(12).collect::<String>());
        super::markdown_draw_test::freeze(format_args!("{clicks} clicks: the end"), &end(&theirs));
        super::markdown_draw_test::freeze(format_args!("{clicks} clicks: first and painted"), &(theirs.first, &theirs.painted));
        assert_eq!(end(&ours), end(&theirs), "{clicks} clicks: both ends meet the pointer");
        assert_eq!((ours.first, ours.painted), (theirs.first, theirs.painted));
    }
}
