//! Own UI kit, stage 6d-2a (.agent/plans/2026-11-29-own-ui-kit-pairs-folding-6d2a.md): runs the same steps in our
//! code editor and in gpui-component's (the harness draws both alike) and reads back the value, the selection and
//! where lines are drawn, for the pair and fold parity tests.

use super::code_editor_harness::{
    Engine, Field, Host, Spec, bounds_of, box_bounds, go_to_line, open, selection, value,
};
use gpui::{
    Entity, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point,
    TestAppContext, VisualTestContext, point, px,
};
use std::time::Duration;

#[derive(Clone, Debug)]
pub(super) enum Step {
    /// Keystrokes, as `simulate_keystrokes` takes them.
    Keys(String),
    /// Text the platform's input method sends, one keystroke's worth (`(`, `"`).
    Type(&'static str),
    /// The caret to the start of a line, as the preview's "open at line" does.
    Line(usize),
    /// The pointer into the gutter of a line, then a press and release on its fold chevron.
    Fold(usize),
    /// The whole value set again, as the preview's Reload does.
    Reload,
    /// The clock moved on, so a background parse lands.
    Wait(u64),
    /// A click 1 px into the character at (line, column in bytes).
    Click(usize, usize),
    /// A drag from one (line, column) to another.
    Drag((usize, usize), (usize, usize)),
    /// Text the input method marks (a composition in progress) at the selection.
    Mark(&'static str),
    /// Text pasted from the clipboard.
    Paste(&'static str),
}

pub(super) fn keys(k: impl Into<String>) -> Step {
    Step::Keys(k.into())
}

/// Byte offset of `line`'s start.
pub(super) fn line_start(text: &str, line: usize) -> usize {
    match line {
        0 => 0,
        n => text
            .match_indices('\n')
            .nth(n - 1)
            .map_or(text.len(), |(i, _)| i + 1),
    }
}

/// Where a line's first character is drawn, `None` when it isn't (hidden in a fold, or outside the editor's box).
pub(super) fn line_top(
    view: &Entity<Host>,
    vcx: &mut VisualTestContext,
    line: usize,
) -> Option<Pixels> {
    let text = value(view, vcx);
    let at = line_start(&text, line);
    let u16 = |b: usize| text[..b].encode_utf16().count();
    // Theirs answers only for the lines it laid out (those in view); ours also for the rows built around them.
    let shown = box_bounds(vcx);
    bounds_of(view, vcx, u16(at)..u16(at) + 1)
        .filter(|b| b.bottom() > shown.top() && b.top() < shown.bottom())
        .map(|b| b.top())
}

/// The point the fold presses use on `line`: 9 px left of its text, at its first row's middle (inside the 14 px
/// chevron box both editors put 2 px into the 18 px lane before the text; `code_editor_fold_test` sweeps the rest).
pub(super) fn chevron(
    view: &Entity<Host>,
    vcx: &mut VisualTestContext,
    line: usize,
) -> Option<Point<Pixels>> {
    let text = value(view, vcx);
    let at = line_start(&text, line);
    let u16 = text[..at].encode_utf16().count();
    let b = bounds_of(view, vcx, u16..u16 + 1)?;
    let left = box_bounds(vcx).left() + px(1.);
    let x = (b.left() - px(9.)).max(left);
    Some(point(x, b.center().y))
}

/// The pointer moved to `at` (so the gutter knows it is hovered), then a left press and release there.
pub(super) fn press(vcx: &mut VisualTestContext, at: Point<Pixels>) {
    let modifiers = Modifiers::default();
    vcx.simulate_event(MouseMoveEvent {
        position: at,
        pressed_button: None,
        modifiers,
    });
    vcx.run_until_parked();
    vcx.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position: at,
        modifiers,
        click_count: 1,
        first_mouse: false,
    });
    vcx.simulate_event(MouseUpEvent {
        button: MouseButton::Left,
        position: at,
        modifiers,
        click_count: 1,
    });
    vcx.run_until_parked();
}

/// The window point 1 px into the character at (line, column).
fn at_char(
    view: &Entity<Host>,
    vcx: &mut VisualTestContext,
    (line, col): (usize, usize),
) -> Point<Pixels> {
    let text = value(view, vcx);
    let at = line_start(&text, line) + col;
    let u16 = text[..at].encode_utf16().count();
    let b = bounds_of(view, vcx, u16..u16 + 1).expect("the character is drawn");
    point(b.left() + px(1.), b.center().y)
}

fn button(vcx: &mut VisualTestContext, at: Point<Pixels>, down: bool) {
    let modifiers = Modifiers::default();
    if down {
        vcx.simulate_event(MouseDownEvent {
            button: MouseButton::Left,
            position: at,
            modifiers,
            click_count: 1,
            first_mouse: false,
        });
    } else {
        vcx.simulate_event(MouseUpEvent {
            button: MouseButton::Left,
            position: at,
            modifiers,
            click_count: 1,
        });
    }
}

pub(super) fn run_step(view: &Entity<Host>, vcx: &mut VisualTestContext, step: &Step) {
    match step {
        Step::Keys(k) => vcx.simulate_keystrokes(k),
        Step::Type(t) => vcx.simulate_input(t),
        Step::Line(n) => go_to_line(view, vcx, *n),
        Step::Fold(n) => {
            if let Some(at) = chevron(view, vcx, *n) {
                press(vcx, at);
            }
        }
        Step::Reload => {
            let text = value(view, vcx);
            let field = view.read_with(vcx, |h, _| match &h.field {
                Field::Ours(i) => Field::Ours(i.clone()),
                Field::Theirs(s) => Field::Theirs(s.clone()),
            });
            // The preview's Reload sets the value, then opens it at a line again.
            vcx.update(|window, cx| match field {
                Field::Ours(i) => i.update(cx, |i, cx| {
                    i.set_value(&text, window, cx);
                    i.set_cursor_line(0, window, cx);
                }),
                Field::Theirs(s) => s.update(cx, |s, cx| {
                    s.set_value(text.clone(), window, cx);
                    s.set_cursor_position(gpui_component::input::Position::new(0, 0), window, cx);
                }),
            });
        }
        Step::Wait(ms) => vcx.executor().advance_clock(Duration::from_millis(*ms)),
        Step::Click(line, col) => {
            let p = at_char(view, vcx, (*line, *col));
            button(vcx, p, true);
            button(vcx, p, false);
        }
        Step::Drag(from, to) => {
            let (a, b) = (at_char(view, vcx, *from), at_char(view, vcx, *to));
            button(vcx, a, true);
            vcx.simulate_event(MouseMoveEvent {
                position: b,
                pressed_button: Some(MouseButton::Left),
                modifiers: Modifiers::default(),
            });
            button(vcx, b, false);
        }
        Step::Mark(t) => {
            use gpui::EntityInputHandler as _;
            let field = view.read_with(vcx, |h, _| match &h.field {
                Field::Ours(i) => Field::Ours(i.clone()),
                Field::Theirs(s) => Field::Theirs(s.clone()),
            });
            vcx.update(|window, cx| match field {
                Field::Ours(i) => i.update(cx, |i, cx| {
                    i.replace_and_mark_text_in_range(None, t, None, window, cx)
                }),
                Field::Theirs(s) => s.update(cx, |s, cx| {
                    s.replace_and_mark_text_in_range(None, t, None, window, cx)
                }),
            });
        }
        Step::Paste(t) => {
            vcx.write_to_clipboard(gpui::ClipboardItem::new_string((*t).to_owned()));
            vcx.simulate_keystrokes(&super::code_editor_harness::cmd("v"));
        }
    }
    vcx.run_until_parked();
}

/// One step's outcome: the value, the selection (anchor, head) and the drawn top of each line in `watched`.
pub(super) type Seen = (String, (usize, usize), Vec<Option<Pixels>>);

pub(super) fn run(
    cx: &mut TestAppContext,
    mut spec: Spec,
    engine: Engine,
    steps: &[Step],
    watched: &[usize],
) -> Vec<Seen> {
    spec.engine = engine;
    let (view, vcx) = open(cx, spec);
    let mut out = Vec::new();
    for step in steps {
        run_step(&view, vcx, step);
        let tops = watched.iter().map(|&l| line_top(&view, vcx, l)).collect();
        out.push((value(&view, vcx), selection(&view, vcx), tops));
    }
    out
}

/// Runs `steps` in both editors and fails at the first step whose outcome differs.
pub(super) fn same(cx: &mut TestAppContext, spec: Spec, steps: &[Step], watched: &[usize]) {
    let theirs = run(cx, spec.clone(), Engine::Theirs, steps, watched);
    let ours = run(cx, spec.clone(), Engine::Ours, steps, watched);
    for (i, (o, t)) in ours.iter().zip(&theirs).enumerate() {
        assert_eq!(
            o, t,
            "after step {i} ({:?}) of {:?} in {:?}",
            steps[i], spec.text, spec.language
        );
    }
}

/// A spec of `language` holding `text`.
pub(super) fn spec(language: &'static str, text: &str) -> Spec {
    let mut s = Spec::new(Engine::Ours, text);
    s.language = language;
    s
}
