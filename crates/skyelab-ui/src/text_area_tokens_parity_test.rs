//! Own UI kit, stage 6c-1 (.agent/plans/2026-11-29-own-ui-kit-composer-6c1.md), criterion 3: our chips edit and move
//! exactly as gpui-base's inline tokens did. The same steps run in a window of each, and the value, the selection
//! and the chips' ranges after every step must be equal. Mouse steps use the window points theirs drew its chips
//! at, so a chip ours places elsewhere fails too.

use super::text_area_harness::redo;
use super::text_area_harness::{cmd, to_start, word};
use super::text_area_tokens_harness::{
    Area, Chip, Engine, Spec, chips, open, select, selection, value,
};
use gpui::{
    ClipboardItem, Entity, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, TestAppContext, VisualTestContext, point, px,
};
use std::ops::Range;

const TEXT: &str = "open @src/lib.rs and model:claude/opus then @b";
const CHIPS: [Chip; 3] = [(5, 16), (21, 38), (44, 46)];

#[derive(Clone, Debug)]
enum Step {
    Keys(String),
    Select(Range<usize>),
    Paste(&'static str),
    /// A press at `frac` of the chip starting at `chip`'s width, `clicks` times, with shift if `shift`.
    Chip {
        chip: usize,
        frac: f32,
        clicks: usize,
        shift: bool,
    },
    /// A drag from the text's first character to the middle of the chip starting at the given byte.
    DragTo(usize),
}

fn keys(k: impl Into<String>) -> Step {
    Step::Keys(k.into())
}

fn repeat(k: &str, n: usize) -> Step {
    keys(vec![k; n].join(" "))
}

fn chip_point(vcx: &mut VisualTestContext, chip: usize, frac: f32) -> Point<Pixels> {
    vcx.run_until_parked();
    let b = vcx
        .debug_bounds(Box::leak(format!("chip-{chip}").into_boxed_str()))
        .unwrap_or_else(|| panic!("chip {chip} is drawn"));
    point(b.left() + b.size.width * frac, b.center().y)
}

fn first_char(vcx: &mut VisualTestContext) -> Point<Pixels> {
    vcx.run_until_parked();
    let b = vcx.debug_bounds("area-field").expect("the field is drawn");
    // Small textarea insets: 1 px border, 8 by 2 padding.
    point(b.left() + px(10.), b.top() + px(10.))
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

fn drag(vcx: &mut VisualTestContext, from: Point<Pixels>, to: Point<Pixels>) {
    vcx.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position: from,
        modifiers: Modifiers::default(),
        click_count: 1,
        first_mouse: false,
    });
    vcx.simulate_event(MouseMoveEvent {
        position: to,
        pressed_button: Some(MouseButton::Left),
        modifiers: Modifiers::default(),
    });
    vcx.simulate_event(MouseUpEvent {
        button: MouseButton::Left,
        position: to,
        modifiers: Modifiers::default(),
        click_count: 1,
    });
}

type State = (String, (usize, usize), Vec<Chip>);
/// Where a mouse step pressed (and, for a drag, let go).
type Points = (Point<Pixels>, Point<Pixels>);

fn state(view: &Entity<Area>, vcx: &mut VisualTestContext) -> State {
    vcx.run_until_parked();
    (value(view, vcx), selection(view, vcx), chips(view, vcx))
}

/// Runs `steps` on a field of `engine`; returns the state after each. Theirs fills `points` with the window points
/// of its mouse steps, ours replays them.
fn run(
    cx: &mut TestAppContext,
    engine: Engine,
    steps: &[Step],
    points: &mut Vec<Points>,
) -> Vec<State> {
    let (view, vcx) = open(cx, Spec::new(engine, TEXT, &CHIPS));
    if engine == Engine::Theirs {
        assert_eq!(chips(&view, vcx).len(), 3, "theirs holds the chips");
    }
    let mut used = 0;
    let mut out = Vec::new();
    for step in steps {
        let mut take = |vcx: &mut VisualTestContext,
                        make: &dyn Fn(&mut VisualTestContext) -> Points| {
            if engine == Engine::Theirs {
                points.push(make(vcx));
            }
            used += 1;
            points[used - 1]
        };
        match step {
            Step::Keys(k) => vcx.simulate_keystrokes(k),
            Step::Select(r) => select(&view, vcx, r.clone()),
            Step::Paste(t) => {
                vcx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string((*t).into())));
                vcx.simulate_keystrokes(&cmd("v"));
            }
            Step::Chip {
                chip,
                frac,
                clicks,
                shift,
            } => {
                let (at, _) = take(vcx, &|vcx| {
                    (chip_point(vcx, *chip, *frac), Point::default())
                });
                press(vcx, at, *clicks, *shift);
            }
            Step::DragTo(chip) => {
                let (from, to) = take(vcx, &|vcx| (first_char(vcx), chip_point(vcx, *chip, 0.5)));
                drag(vcx, from, to);
            }
        }
        out.push(state(&view, vcx));
    }
    out
}

#[gpui::test]
fn keys_and_mouse_on_chips_match_gpui_base(cx: &mut TestAppContext) {
    let steps = [
        keys(to_start()),
        repeat("right", 6),
        repeat("left", 6),
        repeat("shift-right", 3),
        repeat(&word("right"), 4),
        repeat(&word("left"), 4),
        keys("end"),
        keys("home"),
        keys("down"),
        keys("up"),
        Step::Select(16..16),
        keys("backspace"),
        keys(cmd("z")),
        Step::Select(17..17),
        keys("backspace"),
        keys(cmd("z")),
        Step::Select(21..21),
        keys("delete"),
        keys(cmd("z")),
        Step::Select(38..38),
        keys(word("backspace")),
        keys(cmd("z")),
        Step::Select(44..44),
        keys("z"),
        repeat("right", 2),
        keys("z"),
        keys(format!("{} x", cmd("a"))),
        repeat(&cmd("z"), 3),
        repeat(redo(), 2),
        repeat(&cmd("z"), 2),
        Step::Select(3..8),
        Step::Paste("q"),
        keys(cmd("z")),
        Step::Chip {
            chip: 5,
            frac: 0.3,
            clicks: 1,
            shift: false,
        },
        Step::Chip {
            chip: 5,
            frac: 0.7,
            clicks: 1,
            shift: false,
        },
        Step::Chip {
            chip: 21,
            frac: 0.5,
            clicks: 2,
            shift: false,
        },
        Step::DragTo(21),
        Step::Chip {
            chip: 44,
            frac: 0.5,
            clicks: 1,
            shift: true,
        },
    ];
    let mut points = Vec::new();
    let theirs = run(cx, Engine::Theirs, &steps, &mut points);
    let ours = run(cx, Engine::Ours, &steps, &mut points);
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    // Where their layout put each mouse step's press and drag end: ours is pressed at the same window points.
    for (k, (a, b)) in points.iter().enumerate() {
        let xy = |p: &Point<Pixels>| format!("{} {}", f32::from(p.x), f32::from(p.y));
        record.check(format!("point {k}"), format!("{} {}", xy(a), xy(b)));
    }
    for (i, ((step, t), o)) in steps.iter().zip(&theirs).zip(&ours).enumerate() {
        assert_eq!(o, t, "after {step:?}");
        record.check(format!("{i} {step:?}"), format!("{t:?}"));
    }
    record.finish();
}
