//! Own UI kit, stage 6b, criterion 3: our multi-line field edits and moves exactly as gpui-component's `Textarea`
//! did. The same steps run in a window of each, and the value and selection after every step must be equal: line
//! moves keep their column across a short line and a wrapped row, page keys move by the field's height, words
//! cross line breaks, undo groups the same, pasted line breaks are kept, and the mouse picks the same places.

use super::text_area_harness::redo;
use super::text_area_harness::{
    Engine, Spec, bounds_of, cmd, open, selection, to_end, to_start, value, window_point, word,
};
use gpui::{
    ClipboardItem, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point,
    TestAppContext, VisualTestContext, point, px,
};

const PARAGRAPHS: &str =
    "alpha beta gamma delta epsilon zeta eta theta iota\nab\nthe quick brown fox jumps";

#[derive(Clone, Debug)]
enum Step {
    Keys(String),
    Paste(&'static str),
    /// A press 1 px into the character at the UTF-16 offset, `clicks` times, with shift if `extend`.
    Click {
        at: usize,
        clicks: usize,
        extend: bool,
    },
    /// A drag from one offset's character to another's.
    Drag(usize, usize),
}

fn keys(k: impl Into<String>) -> Step {
    Step::Keys(k.into())
}

/// 1 px into the character at UTF-16 `offset`, vertically centered on its row, as theirs draws it.
fn place(
    view: &gpui::Entity<super::text_area_harness::Area>,
    vcx: &mut VisualTestContext,
    offset: usize,
) -> Point<Pixels> {
    let b = bounds_of(view, vcx, offset..offset + 1);
    window_point(view, vcx, point(b.left() + px(1.), b.center().y))
}

fn press(vcx: &mut VisualTestContext, at: Point<Pixels>, clicks: usize, shift: bool) {
    let modifiers = Modifiers {
        shift,
        ..Modifiers::default()
    };
    vcx.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position: at,
        modifiers,
        click_count: clicks,
        first_mouse: false,
    });
    vcx.simulate_event(MouseUpEvent {
        button: MouseButton::Left,
        position: at,
        modifiers,
        click_count: clicks,
    });
}

/// Runs `steps` on a field of `engine` holding `text`; returns (value, anchor, head) after each step. Theirs fills
/// `points` with the window points of its mouse steps, ours replays them.
fn run(
    cx: &mut TestAppContext,
    engine: Engine,
    text: &str,
    steps: &[Step],
    points: &mut Vec<Point<Pixels>>,
) -> Vec<(String, usize, usize)> {
    let (view, vcx) = open(cx, Spec::new(engine, text));
    let mut used = 0;
    let mut at = |view: &_, vcx: &mut VisualTestContext, offset: usize| {
        if engine == Engine::Theirs {
            points.push(place(view, vcx, offset));
        }
        used += 1;
        points[used - 1]
    };
    let mut out = Vec::new();
    for step in steps {
        match step {
            Step::Keys(k) => vcx.simulate_keystrokes(k),
            Step::Paste(text) => {
                vcx.write_to_clipboard(ClipboardItem::new_string((*text).to_owned()));
                vcx.simulate_keystrokes(&cmd("v"));
            }
            Step::Click {
                at: o,
                clicks,
                extend,
            } => {
                let p = at(&view, vcx, *o);
                press(vcx, p, *clicks, *extend);
            }
            Step::Drag(from, to) => {
                let (a, b) = (at(&view, vcx, *from), at(&view, vcx, *to));
                vcx.simulate_mouse_down(a, MouseButton::Left, Modifiers::none());
                vcx.simulate_mouse_move(b, MouseButton::Left, Modifiers::none());
                vcx.simulate_mouse_up(b, MouseButton::Left, Modifiers::none());
            }
        }
        vcx.run_until_parked();
        let (anchor, head) = selection(&view, vcx);
        out.push((value(&view, vcx), anchor, head));
    }
    out
}

fn same_as_theirs(cx: &mut TestAppContext, text: &str, steps: Vec<Step>) {
    let mut points = Vec::new();
    let theirs = run(cx, Engine::Theirs, text, &steps, &mut points);
    let ours = run(cx, Engine::Ours, text, &steps, &mut points);
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    // Where their layout put each mouse step: ours is pressed at the same window points.
    for (k, p) in points.iter().enumerate() {
        record.check(
            format!("point {k}"),
            format!("{} {}", f32::from(p.x), f32::from(p.y)),
        );
    }
    for (i, step) in steps.iter().enumerate() {
        assert_eq!(ours[i], theirs[i], "after step {i}: {step:?}");
        record.check(format!("{i} {step:?}"), format!("{:?}", theirs[i]));
    }
    record.finish();
}

#[gpui::test]
fn line_moves_keep_the_column_as_theirs(cx: &mut TestAppContext) {
    let mut steps = vec![
        keys(to_start()),
        keys("right right right right right right"),
    ];
    steps.extend((0..4).map(|_| keys("down")));
    steps.extend((0..4).map(|_| keys("up")));
    steps.extend([
        keys("end"),
        keys("home"),
        keys("shift-down"),
        keys("shift-down"),
        keys("pagedown"),
        keys("pageup"),
        keys(to_start()),
    ]);
    steps.extend((0..12).map(|_| keys(word("right"))));
    steps.extend((0..4).map(|_| keys(word("left"))));
    same_as_theirs(cx, PARAGRAPHS, steps);
}

#[gpui::test]
fn page_keys_move_by_the_fields_height_as_theirs(cx: &mut TestAppContext) {
    let text: Vec<String> = (1..=12).map(|n| format!("line number {n}")).collect();
    let steps = vec![
        keys(to_start()),
        keys("down down down down down right right right"),
        keys("pagedown"),
        keys("pageup"),
        keys("shift-pagedown"),
        keys("pagedown"),
        keys(to_start()),
        keys("pageup"),
        keys(to_end()),
        keys("pagedown"),
    ];
    same_as_theirs(cx, &text.join("\n"), steps);
}

#[gpui::test]
fn edits_and_undo_as_theirs(cx: &mut TestAppContext) {
    let steps = vec![
        keys(to_end()),
        keys("home"),
        keys("backspace"),
        keys("x enter y"),
        keys(cmd("z")),
        keys(redo()),
        keys(to_start()),
        keys("shift-right shift-right shift-right"),
        keys("enter"),
        keys(cmd("z")),
        Step::Paste("a\nb\tc"),
        keys(cmd("z")),
    ];
    same_as_theirs(cx, PARAGRAPHS, steps);
}

#[gpui::test]
fn the_mouse_picks_what_theirs_picks(cx: &mut TestAppContext) {
    let at = |word: &str| PARAGRAPHS.find(word).expect("in the text") + 1;
    let click = |at, clicks, extend| Step::Click { at, clicks, extend };
    // "zeta" is on the first paragraph's wrapped second row, "ab" on the short line, "quick" on the last paragraph.
    let steps = vec![
        click(at("quick"), 1, false),
        click(at("zeta"), 1, false),
        click(at("ab\n"), 1, false),
        Step::Drag(at("alpha"), at("quick")),
        click(at("zeta"), 1, true),
        click(at("zeta"), 2, false),
        click(at("quick"), 2, false),
        click(at("quick"), 3, false),
        click(at("zeta"), 3, false),
    ];
    same_as_theirs(cx, PARAGRAPHS, steps);
}
