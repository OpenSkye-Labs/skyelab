//! Own UI kit, stage 6d-1, criterion 3: our code editor edits and moves as gpui-component's code editor did. The same
//! steps run in a window of each; the value and the selection after every step must be equal. Covers typing, Enter
//! keeping the line's indent, Tab and Shift-Tab with and without a selection, block indent keys, rows across a soft
//! wrap, pages, the text's ends, undo and redo, pasted line breaks, CRLF text kept as it is, and the mouse.
//! Brackets are never typed: auto-closing pairs are left out of 6d-1 (the plan's question 2).

use super::code_editor_harness::{Engine, Spec, bounds_of, cmd, open, selection, value};
use super::text_area_harness::{redo, to_end, to_start};
use gpui::{
    ClipboardItem, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Point, TestAppContext, VisualTestContext, point, px,
};

#[derive(Clone, Debug)]
enum Step {
    Keys(String),
    Paste(&'static str),
    /// A press 1 px into the character at the UTF-16 offset, `clicks` times.
    Click(usize, usize),
    /// A drag from one offset's character to another's.
    Drag(usize, usize),
}

fn keys(k: impl Into<String>) -> Step {
    Step::Keys(k.into())
}

fn place(
    view: &gpui::Entity<super::code_editor_harness::Host>,
    vcx: &mut VisualTestContext,
    offset: usize,
) -> Point<Pixels> {
    let b = bounds_of(view, vcx, offset..offset + 1).expect("the character is drawn");
    point(b.left() + px(1.), b.center().y)
}

fn mouse(vcx: &mut VisualTestContext, at: Point<Pixels>, clicks: usize, up: bool) {
    let modifiers = Modifiers::default();
    if up {
        vcx.simulate_event(MouseUpEvent {
            button: MouseButton::Left,
            position: at,
            modifiers,
            click_count: clicks,
        });
    } else {
        vcx.simulate_event(MouseDownEvent {
            button: MouseButton::Left,
            position: at,
            modifiers,
            click_count: clicks,
            first_mouse: false,
        });
    }
}

/// Runs `steps` on `text` in one engine: the (value, anchor, head) after each.
fn run(
    cx: &mut TestAppContext,
    engine: Engine,
    text: &str,
    width: f32,
    steps: &[Step],
) -> Vec<(String, (usize, usize))> {
    let mut spec = Spec::new(engine, text);
    spec.width = width;
    let (view, vcx) = open(cx, spec);
    let mut out = Vec::new();
    for step in steps {
        match step {
            Step::Keys(k) => vcx.simulate_keystrokes(k),
            Step::Paste(t) => {
                vcx.write_to_clipboard(ClipboardItem::new_string((*t).to_owned()));
                vcx.simulate_keystrokes(&cmd("v"));
            }
            Step::Click(at, clicks) => {
                let p = place(&view, vcx, *at);
                mouse(vcx, p, *clicks, false);
                mouse(vcx, p, *clicks, true);
            }
            Step::Drag(from, to) => {
                let (a, b) = (place(&view, vcx, *from), place(&view, vcx, *to));
                mouse(vcx, a, 1, false);
                vcx.simulate_event(MouseMoveEvent {
                    position: b,
                    pressed_button: Some(MouseButton::Left),
                    modifiers: Modifiers::default(),
                });
                mouse(vcx, b, 1, true);
            }
        }
        vcx.run_until_parked();
        out.push((value(&view, vcx), selection(&view, vcx)));
    }
    out
}

fn same(cx: &mut TestAppContext, text: &str, width: f32, steps: &[Step]) {
    let theirs = run(cx, Engine::Theirs, text, width, steps);
    let ours = run(cx, Engine::Ours, text, width, steps);
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for (i, (o, t)) in ours.iter().zip(&theirs).enumerate() {
        assert_eq!(o, t, "after step {i} ({:?}) of {text:?}", steps[i]);
        record.check(format!("{i} {:?}", steps[i]), format!("{t:?}"));
    }
    record.finish();
}

const CODE: &str = "fn main() {\n    let total = 1;\n    let name = \"alpha beta\";\n}\n";

#[gpui::test]
fn typing_enter_and_indent_keys_match(cx: &mut TestAppContext) {
    let up = |n: usize| (0..n).map(|_| "up").collect::<Vec<_>>().join(" ");
    same(
        cx,
        CODE,
        480.,
        &[
            // Enter after an opening brace: whatever indent theirs adds there.
            keys("end enter q"),
            keys(cmd("z")),
            keys(to_end()),
            keys(up(3)),
            keys("end"),
            // Enter keeps the line's four spaces.
            keys("enter x"),
            keys("tab"),
            keys("shift-tab"),
            keys("home tab y"),
            keys("shift-tab shift-tab"),
            // A selection over two lines indents and outdents both.
            keys("up shift-down shift-down"),
            keys("tab"),
            keys("shift-tab"),
            keys(cmd("]")),
            keys(cmd("[")),
            keys("backspace backspace"),
            keys(cmd("z")),
            keys(cmd("z")),
            keys(format!("{} {}", redo(), redo())),
        ],
    );
}

#[gpui::test]
fn rows_pages_and_ends_match(cx: &mut TestAppContext) {
    let long = "x".repeat(30);
    let words = (0..40)
        .map(|i| format!("w{i}"))
        .collect::<Vec<_>>()
        .join(" ");
    let text = format!(
        "{long}\n{words}\n{}\nend",
        super::code_editor_harness::code_lines(60)
    );
    same(
        cx,
        &text,
        300.,
        &[
            keys("end"),
            // Down into the wrapped line keeps the column; down again lands on its second row.
            keys("down"),
            keys("down"),
            keys("down down"),
            keys("up up up"),
            keys("pagedown"),
            keys("pagedown"),
            keys("shift-pageup"),
            keys(to_end()),
            keys(format!("shift-{}", to_start())),
            keys("right"),
        ],
    );
}

#[gpui::test]
fn crlf_text_stays_crlf_and_pastes_match(cx: &mut TestAppContext) {
    same(
        cx,
        "first\r\nsecond\r\nthird",
        480.,
        &[
            keys("end x"),
            keys("down end y"),
            keys("down home z"),
            keys("up up"),
            Step::Paste("one\r\ntwo\rthree\n\tfour"),
            keys(cmd("z")),
            keys("shift-end"),
            keys("backspace"),
        ],
    );
}

#[gpui::test]
fn the_mouse_picks_the_same_places(cx: &mut TestAppContext) {
    same(
        cx,
        CODE,
        480.,
        &[
            Step::Click(20, 1),
            Step::Click(22, 2),
            Step::Click(22, 3),
            Step::Drag(3, 40),
            Step::Click(5, 1),
        ],
    );
}
